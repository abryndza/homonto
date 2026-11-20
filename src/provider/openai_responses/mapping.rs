//! Translation between domain types and the Responses API's JSON.

use super::wire;
use crate::{
    conversation::{Conversation, ResponseItem},
    provider::{ModelEvent, ProviderError, Usage},
    tool,
};

const MODEL: &str = "gpt-5-mini";
const REASONING_EFFORT: &str = "high";
const REASONING_SUMMARY: &str = "auto";

pub(super) fn request(conversation: &Conversation) -> wire::Request<'_> {
    wire::Request {
        model: MODEL,
        stream: true,
        // The API keeps the history, so later requests send only the new items and
        // `previous_response_id`. The API cannot continue from a response made with `store: false`.
        store: true,
        previous_response_id: conversation.stored_response_id(),
        // Without this, reasoning items arrive without `encrypted_content`, which `wire` requires.
        include: ["reasoning.encrypted_content"],
        reasoning: wire::ReasoningConfig {
            effort: REASONING_EFFORT,
            summary: REASONING_SUMMARY,
        },
        // Sent with every request, also with `previous_response_id`: it is not verified that the
        // API keeps the tools of the earlier response.
        tools: tools(),
        input: input(conversation),
    }
}

fn tools() -> Vec<wire::Tool> {
    tool::specs()
        .into_iter()
        .map(|spec| wire::Tool::Function {
            name: spec.name,
            description: spec.description,
            parameters: spec.parameters,
            strict: true,
        })
        .collect()
}

/// The first request sends the whole conversation. Later ones send only the new items: the API
/// holds the rest, including the system prompt, as the history of `previous_response_id`.
fn input(conversation: &Conversation) -> Vec<wire::InputItem<'_>> {
    let items = conversation.unstored_items().map(input_item);

    if conversation.stored_response_id().is_some() {
        items.collect()
    } else {
        std::iter::once(developer_message(&conversation.system_prompt))
            .chain(items)
            .collect()
    }
}

/// The system prompt goes first as a `developer` message, like Codex sends it.
fn developer_message(system_prompt: &str) -> wire::InputItem<'_> {
    wire::InputItem::Message {
        id: None,
        role: "developer",
        content: vec![wire::InputContent::InputText {
            text: system_prompt,
        }],
    }
}

fn input_item(item: &ResponseItem) -> wire::InputItem<'_> {
    match item {
        ResponseItem::User { text } => wire::InputItem::Message {
            id: None,
            role: "user",
            content: vec![wire::InputContent::InputText { text }],
        },
        ResponseItem::Assistant { id, text } => wire::InputItem::Message {
            id: id.as_deref(),
            role: "assistant",
            content: vec![wire::InputContent::OutputText { text }],
        },
        ResponseItem::Reasoning {
            id,
            encrypted,
            summary,
        } => wire::InputItem::Reasoning {
            id: id.as_deref(),
            summary: summary
                .iter()
                .map(|text| wire::SummaryPart::SummaryText { text })
                .collect(),
            encrypted_content: encrypted,
        },
        ResponseItem::ToolCall {
            id,
            call_id,
            name,
            arguments,
        } => wire::InputItem::FunctionCall {
            id: id.as_deref(),
            call_id,
            name,
            arguments,
        },
        ResponseItem::ToolAnswer { call_id, text, .. } => wire::InputItem::FunctionCallOutput {
            call_id,
            output: text,
        },
    }
}

/// Maps the `data` of one SSE event. Returns `None` for events the agent doesn't need,
/// and `Err` for events that end the response with an error.
pub(super) fn model_event(data: &str) -> Result<Option<ModelEvent>, ProviderError> {
    let event = serde_json::from_str(data).map_err(|error| {
        ProviderError::InvalidResponse(format!("unparsable event {data}: {error}"))
    })?;

    match event {
        wire::StreamEvent::OutputTextDelta { delta } => Ok(Some(ModelEvent::TextChunk(delta))),
        wire::StreamEvent::ReasoningSummaryPartAdded => Ok(Some(ModelEvent::ReasoningPartStarted)),
        wire::StreamEvent::ReasoningSummaryPartDone { part } => {
            Ok(Some(ModelEvent::ReasoningPartFinished(part.text)))
        }
        wire::StreamEvent::OutputItemDone { item } => {
            Ok(completed_item(item).map(ModelEvent::ItemCompleted))
        }
        wire::StreamEvent::Completed { response } => Ok(Some(ModelEvent::Done {
            response_id: response.id,
            usage: usage(&response.usage),
        })),
        wire::StreamEvent::Failed { response } => Err(api_error(response.error)),
        wire::StreamEvent::Incomplete { response } => Err(ProviderError::Incomplete {
            reason: response.incomplete_details.reason,
        }),
        wire::StreamEvent::Error(error) => Err(api_error(error)),
        wire::StreamEvent::Ignored => Ok(None),
    }
}

fn completed_item(item: wire::OutputItem) -> Option<ResponseItem> {
    match item {
        wire::OutputItem::Message { id, role, content } if role == "assistant" => {
            assistant_text(content).map(|text| ResponseItem::Assistant { id, text })
        }
        wire::OutputItem::Reasoning {
            id,
            encrypted_content,
            summary,
        } => Some(ResponseItem::Reasoning {
            id,
            encrypted: encrypted_content,
            summary: summary.into_iter().map(|part| part.text).collect(),
        }),
        wire::OutputItem::FunctionCall {
            id,
            call_id,
            name,
            arguments,
        } => Some(ResponseItem::ToolCall {
            id,
            call_id,
            name,
            arguments,
        }),
        wire::OutputItem::Message { .. } | wire::OutputItem::Ignored => None,
    }
}

/// Joins the `output_text` parts, or returns `None` if there are none.
fn assistant_text(content: Vec<wire::OutputContent>) -> Option<String> {
    let texts: Vec<String> = content
        .into_iter()
        .filter_map(|part| match part {
            wire::OutputContent::OutputText { text } => Some(text),
            wire::OutputContent::Ignored => None,
        })
        .collect();

    (!texts.is_empty()).then(|| texts.concat())
}

fn usage(usage: &wire::Usage) -> Usage {
    Usage {
        input_tokens: usage.input_tokens,
        output_tokens: usage.output_tokens,
        reasoning_tokens: usage.output_tokens_details.reasoning_tokens,
    }
}

/// Classifies a response with an error status. Only this provider sees HTTP status codes.
pub(super) fn http_error(status: reqwest::StatusCode, body: &str) -> ProviderError {
    // A body that isn't the API's error JSON (e.g. from a proxy) is shown as it is.
    let (code, message) = match serde_json::from_str::<wire::ErrorResponse>(body) {
        Ok(response) => (response.error.code, response.error.message),
        Err(_) => (None, body.to_owned()),
    };

    let variant = if matches!(
        status,
        reqwest::StatusCode::UNAUTHORIZED | reqwest::StatusCode::FORBIDDEN
    ) {
        ProviderError::Auth
    } else if let Some(variant) = variant_for_code(code.as_deref()) {
        variant
    } else if status == reqwest::StatusCode::TOO_MANY_REQUESTS {
        ProviderError::RateLimited
    } else if status.is_server_error() {
        ProviderError::Unavailable
    } else {
        ProviderError::Other
    };
    variant(format!("HTTP {status}: {message}"))
}

fn api_error(error: wire::ApiError) -> ProviderError {
    let variant = variant_for_code(error.code.as_deref()).unwrap_or(ProviderError::Other);
    variant(error.message)
}

/// The variant for an `error.code` of the API, or `None` if the code says nothing the agent can act on.
fn variant_for_code(code: Option<&str>) -> Option<fn(String) -> ProviderError> {
    match code? {
        "rate_limit_exceeded" => Some(ProviderError::RateLimited),
        "insufficient_quota" => Some(ProviderError::QuotaExceeded),
        "context_length_exceeded" => Some(ProviderError::ContextTooLong),
        _ => None,
    }
}
