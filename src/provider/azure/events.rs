use crate::provider::azure::api::{ApiError, ContentPart, ErrorCode, OutputItem, StreamEvent};
use crate::provider::azure::conversation::AzureConversation;
use crate::provider::{ConversationItem, ModelEvent, ProviderError};

/// Maps the data of one SSE event to what the caller sees. Completed items go into the
/// conversation before their event is returned. Events the caller doesn't need give `None`.
pub(super) fn map_event(
    conversation: &mut AzureConversation,
    data: &str,
) -> Result<Option<ModelEvent>, ProviderError> {
    let event: StreamEvent =
        serde_json::from_str(data).map_err(|error| ProviderError::InvalidResponse {
            source: Box::new(error),
        })?;

    Ok(match event {
        StreamEvent::TextDelta { delta } => Some(ModelEvent::TextChunk(delta)),
        StreamEvent::ReasoningSummaryDelta { delta } => {
            Some(ModelEvent::ReasoningSummaryChunk(delta))
        }
        StreamEvent::ItemDone { item } => record_item(conversation, item),
        StreamEvent::Completed { response } => Some(ModelEvent::Completed {
            usage: response.usage.into(),
        }),
        StreamEvent::Failed { response } => return Err(api_error(response.error)),
        StreamEvent::Incomplete { response } => {
            return Err(ProviderError::Incomplete {
                reason: response.incomplete_details.reason,
            });
        }
        StreamEvent::Other => None,
    })
}

/// Encrypted reasoning only goes back to the model, so it gives no event.
fn record_item(conversation: &mut AzureConversation, item: OutputItem) -> Option<ModelEvent> {
    let item = match item {
        OutputItem::Message { content } => ConversationItem::Assistant {
            text: content.into_iter().filter_map(output_text).collect(),
        },
        OutputItem::FunctionCall {
            call_id,
            name,
            arguments,
        } => ConversationItem::ToolCall {
            call_id,
            name,
            arguments,
        },
        OutputItem::Reasoning { encrypted_content } => {
            conversation.push_reasoning(encrypted_content);
            return None;
        }
        OutputItem::Other => return None,
    };
    conversation.push_completed(&item);
    Some(ModelEvent::ItemCompleted(item))
}

fn api_error(ApiError { code, message }: ApiError) -> ProviderError {
    match code {
        Some(ErrorCode::RateLimitExceeded) => ProviderError::RateLimited {
            message,
            retry_after: None,
        },
        Some(ErrorCode::InsufficientQuota) => ProviderError::QuotaExceeded { message },
        Some(ErrorCode::ContextLengthExceeded) => ProviderError::ContextTooLong { message },
        Some(ErrorCode::ServerError) => ProviderError::Unavailable { message },
        Some(ErrorCode::Other) | None => ProviderError::Unknown { message },
    }
}

fn output_text(part: ContentPart) -> Option<String> {
    match part {
        ContentPart::OutputText { text } => Some(text),
        ContentPart::Other => None,
    }
}

#[cfg(test)]
mod tests {
    use fake_azure::{ResponseSteps, Step, USAGE};
    use serde_json::{Value, json};

    use super::*;
    use crate::provider::{ConversationItem, Usage};

    #[test]
    fn text_chunks_join_into_the_completed_message() {
        let mut conversation = AzureConversation::from_history(&[]);

        let events = map_steps(
            &mut conversation,
            ResponseSteps::new().text(["17 × 23", " = 391"]).build(),
        );

        assert_eq!(
            events.get(..3),
            Some(
                [
                    ModelEvent::TextChunk("17 × 23".to_owned()),
                    ModelEvent::TextChunk(" = 391".to_owned()),
                    ModelEvent::ItemCompleted(ConversationItem::Assistant {
                        text: "17 × 23 = 391".to_owned()
                    }),
                ]
                .as_slice()
            )
        );
    }

    #[test]
    fn reasoning_summary_streams_in_chunks() {
        let mut conversation = AzureConversation::from_history(&[]);

        let events = map_steps(
            &mut conversation,
            ResponseSteps::new().reasoning(["Liczę ", "17×23."]).build(),
        );

        assert_eq!(
            events.get(..2),
            Some(
                [
                    ModelEvent::ReasoningSummaryChunk("Liczę ".to_owned()),
                    ModelEvent::ReasoningSummaryChunk("17×23.".to_owned()),
                ]
                .as_slice()
            )
        );
    }

    #[test]
    fn reasoning_is_no_completed_item() {
        let mut conversation = AzureConversation::from_history(&[]);

        let events = map_steps(
            &mut conversation,
            ResponseSteps::new().reasoning(["Liczę."]).build(),
        );

        assert!(
            !events
                .iter()
                .any(|event| matches!(event, ModelEvent::ItemCompleted(_))),
            "{events:?}"
        );
    }

    #[test]
    fn a_tool_call_completes_as_a_tool_call() {
        let mut conversation = AzureConversation::from_history(&[]);

        let events = map_steps(
            &mut conversation,
            ResponseSteps::new()
                .tool_call("read", r#"{"path":"src/main.rs"}"#)
                .build(),
        );

        assert_eq!(
            events.first(),
            Some(&ModelEvent::ItemCompleted(ConversationItem::ToolCall {
                call_id: "call_1".to_owned(),
                name: "read".to_owned(),
                arguments: r#"{"path":"src/main.rs"}"#.to_owned(),
            }))
        );
    }

    #[test]
    fn completed_items_and_encrypted_reasoning_go_back_in_the_next_request() {
        let mut conversation = AzureConversation::from_history(&[ConversationItem::User {
            text: "What is in src/main.rs?".to_owned(),
        }]);

        map_steps(
            &mut conversation,
            ResponseSteps::new()
                .reasoning(["Reading the file."])
                .text(["I will read it."])
                .tool_call("read", r#"{"path":"src/main.rs"}"#)
                .build(),
        );

        assert_eq!(
            serde_json::to_value(conversation.items()).unwrap(),
            json!([
                {"role": "user", "content": "What is in src/main.rs?"},
                {"type": "reasoning", "summary": [], "encrypted_content": "encrypted_rs_1"},
                {"role": "assistant", "content": "I will read it."},
                {"type": "function_call", "call_id": "call_1", "name": "read",
                 "arguments": "{\"path\":\"src/main.rs\"}"},
            ])
        );
    }

    #[test]
    fn the_response_completes_with_its_usage() {
        let mut conversation = AzureConversation::from_history(&[]);

        let events = map_steps(&mut conversation, ResponseSteps::new().text(["Hi"]).build());

        assert_eq!(
            events.last(),
            Some(&ModelEvent::Completed {
                usage: Usage {
                    input_tokens: USAGE.input_tokens,
                    cached_input_tokens: USAGE.cached_input_tokens,
                    output_tokens: USAGE.output_tokens,
                    reasoning_tokens: USAGE.reasoning_tokens,
                }
            })
        );
    }

    #[test]
    fn a_failed_response_is_an_error_by_its_code() {
        assert!(matches!(
            failed_with_code("rate_limit_exceeded"),
            ProviderError::RateLimited {
                retry_after: None,
                ..
            }
        ));
        assert!(matches!(
            failed_with_code("insufficient_quota"),
            ProviderError::QuotaExceeded { .. }
        ));
        assert!(matches!(
            failed_with_code("context_length_exceeded"),
            ProviderError::ContextTooLong { .. }
        ));
        assert!(matches!(
            failed_with_code("server_error"),
            ProviderError::Unavailable { .. }
        ));
        assert!(matches!(
            failed_with_code("invalid_prompt"),
            ProviderError::Unknown { .. }
        ));
    }

    #[test]
    fn a_failed_response_without_a_code_is_unknown() {
        for body in [
            json!({"message": "Try again."}),
            json!({"code": null, "message": "Try again."}),
        ] {
            let error = failed_with(&body);

            assert!(matches!(error, ProviderError::Unknown { .. }), "{error:?}");
        }
    }

    #[test]
    fn an_incomplete_response_is_an_error_with_its_reason() {
        let data = json!({
            "type": "response.incomplete",
            "response": {"incomplete_details": {"reason": "max_output_tokens"}},
        });

        let error =
            map_event(&mut AzureConversation::from_history(&[]), &data.to_string()).unwrap_err();

        assert!(
            matches!(&error, ProviderError::Incomplete { reason } if reason == "max_output_tokens"),
            "{error:?}"
        );
    }

    #[test]
    fn unreadable_data_is_an_invalid_response() {
        let error = map_event(
            &mut AzureConversation::from_history(&[]),
            r#"{"type": "response.output_text.delta""#,
        )
        .unwrap_err();

        assert!(
            matches!(error, ProviderError::InvalidResponse { .. }),
            "{error:?}"
        );
    }

    fn failed_with_code(code: &str) -> ProviderError {
        failed_with(&json!({"code": code, "message": "Try again."}))
    }

    fn failed_with(error: &Value) -> ProviderError {
        let data = json!({"type": "response.failed", "response": {"error": error}});

        map_event(&mut AzureConversation::from_history(&[]), &data.to_string()).unwrap_err()
    }

    /// The events of a whole response, without the skipped ones.
    fn map_steps(conversation: &mut AzureConversation, steps: Vec<Step>) -> Vec<ModelEvent> {
        steps
            .into_iter()
            .filter_map(|step| {
                let Step::Event {
                    data: Some(data), ..
                } = step
                else {
                    panic!("ResponseSteps gave a step without data: {step:?}");
                };
                map_event(conversation, &data).unwrap()
            })
            .collect()
    }
}
