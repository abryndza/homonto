//! Mapping between domain types and the wire format.

use super::errors;
use super::wire::{
    ContentPart, InputItem, InputMessage, InputReasoning, OutputItem, OutputPart, Reasoning,
    Request, StreamEvent, WireUsage,
};
use crate::conversation::{Conversation, ResponseItem};
use crate::provider::{ModelEvent, ProviderError, Usage};

const MODEL: &str = "gpt-5-mini";
const EFFORT: &str = "low";

/// Serializes the conversation into the request body.
pub(super) fn request_body(conversation: &Conversation) -> Result<String, ProviderError> {
    let mut input = Vec::new();
    // An empty system prompt (e.g. `--print`) sends no developer message at all.
    if !conversation.system_prompt.is_empty() {
        input.push(message(
            None,
            "developer",
            "input_text",
            &conversation.system_prompt,
        ));
    }
    for item in &conversation.items {
        input.push(match item {
            ResponseItem::User { text } => message(None, "user", "input_text", text),
            ResponseItem::Assistant { id, text } => {
                message(id.as_deref(), "assistant", "output_text", text)
            }
            ResponseItem::Reasoning { id, encrypted } => InputItem::Reasoning(InputReasoning {
                kind: "reasoning",
                id: id.as_deref(),
                summary: [],
                encrypted_content: encrypted,
            }),
        });
    }
    serde_json::to_string(&Request {
        model: MODEL,
        stream: true,
        store: false,
        include: ["reasoning.encrypted_content"],
        reasoning: Reasoning { effort: EFFORT },
        input,
    })
    .map_err(|e| ProviderError::Other(format!("cannot serialize request: {e}")))
}

/// A message input item with a single text part.
fn message<'a>(
    id: Option<&'a str>,
    role: &'static str,
    kind: &'static str,
    text: &'a str,
) -> InputItem<'a> {
    InputItem::Message(InputMessage {
        id,
        role,
        content: vec![ContentPart { kind, text }],
    })
}

/// Maps one SSE `data` payload to a model event. `Ok(None)` means "ignore".
pub(super) fn map_event(data: &str) -> Result<Option<ModelEvent>, ProviderError> {
    let event: StreamEvent = serde_json::from_str(data)
        .map_err(|e| ProviderError::InvalidResponse(format!("bad event JSON: {e}")))?;
    Ok(match event {
        StreamEvent::OutputTextDelta { delta } => Some(ModelEvent::TextChunk(delta)),
        StreamEvent::OutputItemDone {
            item: OutputItem::Message { id, role, content },
        } if role == "assistant" => {
            let texts: Vec<String> = content
                .into_iter()
                .filter_map(|part| match part {
                    OutputPart::OutputText { text } => Some(text),
                    OutputPart::Other => None,
                })
                .collect();
            // A message without any `output_text` is skipped.
            if texts.is_empty() {
                None
            } else {
                Some(ModelEvent::ItemCompleted(ResponseItem::Assistant {
                    id,
                    text: texts.concat(),
                }))
            }
        }
        StreamEvent::OutputItemDone {
            item:
                OutputItem::Reasoning {
                    id,
                    encrypted_content,
                },
        } => Some(ModelEvent::ItemCompleted(ResponseItem::Reasoning {
            id,
            encrypted: encrypted_content,
        })),
        StreamEvent::Completed { response } => Some(ModelEvent::Done {
            usage: usage(response.usage),
        }),
        StreamEvent::Failed { response } => {
            let (code, message) = response.error.map_or((None, None), |e| (e.code, e.message));
            return Err(stream_error(code, message, "response failed"));
        }
        StreamEvent::Incomplete { response } => {
            return Err(ProviderError::Incomplete {
                reason: response
                    .incomplete_details
                    .and_then(|d| d.reason)
                    .unwrap_or_else(|| "unknown".to_string()),
            });
        }
        StreamEvent::Error {
            code,
            message,
            error,
        } => {
            let (code, message) = match error {
                Some(e) => (e.code.or(code), e.message.or(message)),
                None => (code, message),
            };
            return Err(stream_error(code, message, "error event"));
        }
        _ => None,
    })
}

fn stream_error(
    code: Option<String>,
    message: Option<String>,
    default_message: &str,
) -> ProviderError {
    errors::from_error_code(
        code.as_deref(),
        message.as_deref().unwrap_or(default_message),
    )
}

fn usage(wire: WireUsage) -> Usage {
    Usage {
        input_tokens: wire.input_tokens,
        output_tokens: wire.output_tokens,
        reasoning_tokens: wire.output_tokens_details.reasoning_tokens,
    }
}
