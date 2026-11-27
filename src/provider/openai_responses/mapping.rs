use super::{
    OpenAiResponsesConfig,
    cursor::{NextCursor, StoredResponse},
    wire,
};
use crate::{
    conversation::{ResponseItem, ToolSpec},
    provider::{ModelEvent, ModelRequest, ProviderError, Usage},
};

/// `stored` is the stored response to continue from, if the request's cursor is usable.
pub(super) fn request<'a>(
    request: ModelRequest<'a>,
    stored: Option<&'a StoredResponse>,
    config: &'a OpenAiResponsesConfig,
) -> wire::Request<'a> {
    wire::Request {
        model: &config.model,
        stream: true,
        // The API keeps the history, so later requests send only the new items and
        // `previous_response_id`. The API cannot continue from a response made with `store: false`.
        store: true,
        previous_response_id: stored.map(|stored| stored.id.as_str()),
        // Without this, reasoning items arrive without `encrypted_content`, which `wire` requires.
        include: ["reasoning.encrypted_content"],
        reasoning: wire::ReasoningConfig {
            effort: &config.reasoning_effort,
            summary: &config.reasoning_summary,
        },
        // Sent with every request, also with `previous_response_id`: it is not verified that the
        // API keeps the tools of the earlier response.
        tools: tools(request.tools),
        input: input(request, stored),
    }
}

fn tools(specs: &[ToolSpec]) -> Vec<wire::Tool<'_>> {
    specs
        .iter()
        .map(|spec| wire::Tool::Function {
            name: spec.name,
            description: spec.description,
            parameters: &spec.parameters,
            strict: true,
        })
        .collect()
}

/// Without a stored response, the request sends the whole conversation. With one, it sends only
/// the newer items: the API holds the rest, including the system prompt, as its history.
fn input<'a>(
    request: ModelRequest<'a>,
    stored: Option<&StoredResponse>,
) -> Vec<wire::InputItem<'a>> {
    match stored {
        Some(stored) => request
            .items
            .iter()
            .skip(stored.item_count)
            .map(input_item)
            .collect(),
        None => std::iter::once(developer_message(request.system_prompt))
            .chain(request.items.iter().map(input_item))
            .collect(),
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

/// Returns `None` for events the agent doesn't need, and `Err` for events that end the
/// response with an error. `next_cursor` counts the completed items for the cursor in `Done`.
pub(super) fn model_event(
    data: &str,
    next_cursor: &mut NextCursor,
) -> Result<Option<ModelEvent>, ProviderError> {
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
            let item = completed_item(item);
            if item.is_some() {
                next_cursor.item_completed();
            }
            Ok(item.map(ModelEvent::ItemCompleted))
        }
        wire::StreamEvent::Completed { response } => Ok(Some(ModelEvent::Done {
            cursor: Some(next_cursor.at(response.id)),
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

/// Only this provider sees HTTP status codes.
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

/// `None` if the code says nothing the agent can act on.
fn variant_for_code(code: Option<&str>) -> Option<fn(String) -> ProviderError> {
    match code? {
        "rate_limit_exceeded" => Some(ProviderError::RateLimited),
        "insufficient_quota" => Some(ProviderError::QuotaExceeded),
        "context_length_exceeded" => Some(ProviderError::ContextTooLong),
        _ => None,
    }
}
