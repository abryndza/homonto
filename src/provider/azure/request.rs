use crate::provider::Effort;
use crate::provider::azure::api::{Reasoning, Request};
use crate::provider::azure::conversation::Conversation;

/// The body of the next request: the whole conversation, since nothing is stored on the
/// server (`store: false`).
pub(super) fn request<'a>(
    conversation: &'a Conversation,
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
        include: ["reasoning.encrypted_content"],
        reasoning: Reasoning {
            effort: effort_name(effort),
            // Without it, the stream has no reasoning summary events.
            summary: "auto",
        },
    }
}

fn effort_name(effort: Effort) -> &'static str {
    match effort {
        Effort::Low => "low",
        Effort::Medium => "medium",
        Effort::High => "high",
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::provider::{ConversationItem, Input};

    #[test]
    fn history_comes_first_in_the_short_form() {
        let conversation = Conversation::from_history(&[
            user("Read src/main.rs"),
            ConversationItem::ToolCall {
                call_id: "call_1".to_owned(),
                name: "read".to_owned(),
                arguments: r#"{"path":"src/main.rs"}"#.to_owned(),
            },
            ConversationItem::ToolAnswer {
                call_id: "call_1".to_owned(),
                text: "fn main() {}".to_owned(),
            },
            ConversationItem::Assistant {
                text: "It prints nothing.".to_owned(),
            },
        ]);

        assert_eq!(
            input(&conversation),
            json!([
                {"role": "user", "content": "Read src/main.rs"},
                {"type": "function_call", "call_id": "call_1", "name": "read",
                 "arguments": "{\"path\":\"src/main.rs\"}"},
                {"type": "function_call_output", "call_id": "call_1", "output": "fn main() {}"},
                {"role": "assistant", "content": "It prints nothing."},
            ])
        );
    }

    #[test]
    fn a_pushed_user_message_comes_after_the_history() {
        let mut conversation = Conversation::from_history(&[user("Hi")]);

        conversation.push(Input::UserMessage("What is 17*23?".to_owned()));

        assert_eq!(
            input(&conversation),
            json!([
                {"role": "user", "content": "Hi"},
                {"role": "user", "content": "What is 17*23?"},
            ])
        );
    }

    #[test]
    fn a_pushed_tool_answer_is_a_function_call_output() {
        let mut conversation = Conversation::default();

        conversation.push(Input::ToolAnswer {
            call_id: "call_1".to_owned(),
            text: "fn main() {}".to_owned(),
        });

        assert_eq!(
            input(&conversation),
            json!([
                {"type": "function_call_output", "call_id": "call_1", "output": "fn main() {}"},
            ])
        );
    }

    #[test]
    fn the_body_streams_without_storing_and_asks_for_encrypted_reasoning() {
        let mut body = body(&Conversation::from_history(&[user("Hi")]), Effort::Low);
        body.as_object_mut().unwrap().remove("input");

        assert_eq!(
            body,
            json!({
                "model": "gpt-5-mini",
                "instructions": "Be brief.",
                "stream": true,
                "store": false,
                "include": ["reasoning.encrypted_content"],
                "reasoning": {"effort": "low", "summary": "auto"},
            })
        );
    }

    #[test]
    fn effort_is_sent_by_name() {
        let conversation = Conversation::default();

        let sent = [Effort::Low, Effort::Medium, Effort::High]
            .map(|effort| field(body(&conversation, effort), "/reasoning/effort"));

        assert_eq!(sent, [json!("low"), json!("medium"), json!("high")]);
    }

    fn user(text: &str) -> ConversationItem {
        ConversationItem::User {
            text: text.to_owned(),
        }
    }

    fn input(conversation: &Conversation) -> Value {
        field(body(conversation, Effort::Low), "/input")
    }

    fn field(mut body: Value, pointer: &str) -> Value {
        body.pointer_mut(pointer).map(Value::take).unwrap()
    }

    fn body(conversation: &Conversation, effort: Effort) -> Value {
        serde_json::to_value(request(conversation, "Be brief.", "gpt-5-mini", effort)).unwrap()
    }
}
