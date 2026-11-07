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
        input.push(InputItem::Message(InputMessage {
            id: None,
            role: "developer",
            content: vec![ContentPart {
                kind: "input_text",
                text: &conversation.system_prompt,
            }],
        }));
    }
    for item in &conversation.items {
        input.push(match item {
            ResponseItem::User { text } => InputItem::Message(InputMessage {
                id: None,
                role: "user",
                content: vec![ContentPart {
                    kind: "input_text",
                    text,
                }],
            }),
            ResponseItem::Assistant { id, text } => InputItem::Message(InputMessage {
                id: id.as_deref(),
                role: "assistant",
                content: vec![ContentPart {
                    kind: "output_text",
                    text,
                }],
            }),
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
            let error = response.error;
            return Err(errors::from_error_code(
                error.as_ref().and_then(|e| e.code.as_deref()),
                error
                    .as_ref()
                    .and_then(|e| e.message.as_deref())
                    .unwrap_or("response failed"),
            ));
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
            return Err(errors::from_error_code(
                code.as_deref(),
                message.as_deref().unwrap_or("error event"),
            ));
        }
        _ => None,
    })
}

fn usage(wire: WireUsage) -> Usage {
    Usage {
        input_tokens: wire.input_tokens,
        output_tokens: wire.output_tokens,
        reasoning_tokens: wire.output_tokens_details.reasoning_tokens,
    }
}
