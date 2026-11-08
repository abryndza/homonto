//! Translation between domain types and the Responses API's JSON.

use super::wire;
use crate::{
    conversation::{Conversation, ResponseItem},
    provider::{ModelEvent, ProviderError, Usage},
};

const MODEL: &str = "gpt-5-mini";
const REASONING_EFFORT: &str = "low";

pub(super) fn request(conversation: &Conversation) -> wire::Request<'_> {
    wire::Request {
        model: MODEL,
        stream: true,
        // The API stores responses by default. The provider is stateless, so the
        // reasoning comes back encrypted and is sent with the history instead.
        store: false,
        include: ["reasoning.encrypted_content"],
        reasoning: wire::ReasoningConfig {
            effort: REASONING_EFFORT,
        },
        input: input(conversation),
    }
}

/// The system prompt goes first as a `developer` message, like Codex sends it.
fn input(conversation: &Conversation) -> Vec<wire::InputItem<'_>> {
    let developer = wire::InputItem::Message {
        id: None,
        role: "developer",
        content: vec![wire::InputContent::InputText {
            text: &conversation.system_prompt,
        }],
    };

    std::iter::once(developer)
        .chain(conversation.items.iter().map(input_item))
        .collect()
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
        ResponseItem::Reasoning { id, encrypted } => wire::InputItem::Reasoning {
            id: id.as_deref(),
            summary: [],
            encrypted_content: encrypted,
        },
    }
}

/// Maps the `data` of one SSE event. Returns `None` for events the agent doesn't need.
pub(super) fn model_event(data: &str) -> Result<Option<ModelEvent>, ProviderError> {
    let event = serde_json::from_str(data)
        .map_err(|error| ProviderError::Other(format!("unparsable event {data}: {error}")))?;

    Ok(match event {
        wire::StreamEvent::OutputTextDelta { delta } => Some(ModelEvent::TextChunk(delta)),
        wire::StreamEvent::OutputItemDone { item } => {
            completed_item(item).map(ModelEvent::ItemCompleted)
        }
        wire::StreamEvent::Completed { response } => Some(ModelEvent::Done {
            usage: usage(response.usage),
        }),
        wire::StreamEvent::Ignored => None,
    })
}

fn completed_item(item: wire::OutputItem) -> Option<ResponseItem> {
    match item {
        wire::OutputItem::Message { id, role, content } if role == "assistant" => {
            assistant_text(content).map(|text| ResponseItem::Assistant { id, text })
        }
        wire::OutputItem::Reasoning {
            id,
            encrypted_content,
        } => Some(ResponseItem::Reasoning {
            id,
            encrypted: encrypted_content,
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

fn usage(usage: wire::Usage) -> Usage {
    Usage {
        input_tokens: usage.input_tokens,
        output_tokens: usage.output_tokens,
        reasoning_tokens: usage.output_tokens_details.reasoning_tokens,
    }
}
