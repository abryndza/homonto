use crate::provider::Effort;
use crate::provider::azure::api::{Include, Reasoning, Request, Summary};
use crate::provider::azure::conversation::AzureConversation;

/// The body of the next request: the whole conversation, since nothing is stored on the
/// server (`store: false`).
pub(super) fn request_body<'a>(
    conversation: &'a AzureConversation,
    system_prompt: &'a str,
    model: &'a str,
    effort: Effort,
) -> Request<'a> {
    Request {
        model,
        instructions: system_prompt,
        input: conversation.items(),
        stream: true,
        store: false,
        // Without it, reasoning items come back without the encrypted reasoning that later
        // requests have to send back.
        include: [Include::ReasoningEncryptedContent],
        reasoning: Reasoning {
            effort: effort.into(),
            // Without it, the stream has no reasoning summary events.
            summary: Summary::Auto,
        },
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::provider::ConversationItem;

    #[test]
    fn the_body_streams_without_storing_and_asks_for_encrypted_reasoning() {
        let conversation = AzureConversation::from_history(&[ConversationItem::User {
            text: "Hi".to_owned(),
        }]);

        assert_eq!(
            body(&conversation, Effort::Low),
            json!({
                "model": "gpt-5-mini",
                "instructions": "Be brief.",
                "input": [{"role": "user", "content": "Hi"}],
                "stream": true,
                "store": false,
                "include": ["reasoning.encrypted_content"],
                "reasoning": {"effort": "low", "summary": "auto"},
            })
        );
    }

    #[test]
    fn effort_is_sent_by_name() {
        let conversation = AzureConversation::from_history(&[]);

        let sent = [Effort::Low, Effort::Medium, Effort::High].map(|effort| {
            body(&conversation, effort)
                .pointer_mut("/reasoning/effort")
                .map(Value::take)
                .unwrap()
        });

        assert_eq!(sent, [json!("low"), json!("medium"), json!("high")]);
    }

    fn body(conversation: &AzureConversation, effort: Effort) -> Value {
        serde_json::to_value(request_body(
            conversation,
            "Be brief.",
            "gpt-5-mini",
            effort,
        ))
        .unwrap()
    }
}
