use serde_json::Value;

use crate::api::responses::api::{InputItem, Role, TypedItem};
use crate::provider::{ConversationItem, Input};

#[derive(Debug)]
pub(super) struct ResponsesConversation {
    items: Vec<InputItem>,
}

impl ResponsesConversation {
    pub(super) fn from_history(history: &[ConversationItem]) -> Self {
        Self {
            items: history.iter().map(input_item).collect(),
        }
    }

    pub(super) fn push(&mut self, input: Input) {
        match input {
            Input::UserMessage(text) => self.items.push(message(Role::User, text)),
            Input::ToolAnswer { call_id, text } => self.items.push(tool_answer(call_id, text)),
        }
    }

    /// An item the model completed in the current response.
    pub(super) fn push_completed(&mut self, item: &ConversationItem) {
        self.items.push(input_item(item));
    }

    pub(super) fn push_reasoning(&mut self, encrypted_content: String) {
        self.items.push(InputItem::Typed(TypedItem::Reasoning {
            summary: [],
            encrypted_content,
        }));
    }

    pub(super) fn items(&self) -> &[InputItem] {
        &self.items
    }
}

fn input_item(item: &ConversationItem) -> InputItem {
    match item {
        ConversationItem::User { text } => message(Role::User, text.clone()),
        ConversationItem::Assistant { text } => message(Role::Assistant, text.clone()),
        ConversationItem::ToolCall {
            call_id,
            name,
            arguments,
        } => InputItem::Typed(TypedItem::FunctionCall {
            call_id: call_id.clone(),
            name: name.clone(),
            arguments: arguments_text(arguments),
        }),
        ConversationItem::ToolAnswer { call_id, text } => {
            tool_answer(call_id.clone(), text.clone())
        }
    }
}

fn message(role: Role, content: String) -> InputItem {
    InputItem::Message { role, content }
}

/// Text that was not JSON goes back as the model wrote it.
fn arguments_text(arguments: &Value) -> String {
    match arguments.as_str() {
        Some(text) => text.to_owned(),
        None => arguments.to_string(),
    }
}

fn tool_answer(call_id: String, output: String) -> InputItem {
    InputItem::Typed(TypedItem::FunctionCallOutput { call_id, output })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn history_user_message_is_a_user_message() {
        let conversation = ResponsesConversation::from_history(&[user("Read src/main.rs")]);

        assert_eq!(
            sent(&conversation),
            json!([{"role": "user", "content": "Read src/main.rs"}])
        );
    }

    #[test]
    fn history_assistant_message_is_an_assistant_message() {
        let conversation = ResponsesConversation::from_history(&[ConversationItem::Assistant {
            text: "It prints nothing.".to_owned(),
        }]);

        assert_eq!(
            sent(&conversation),
            json!([{"role": "assistant", "content": "It prints nothing."}])
        );
    }

    #[test]
    fn history_tool_call_is_a_function_call() {
        let conversation = ResponsesConversation::from_history(&[ConversationItem::ToolCall {
            call_id: "call_1".to_owned(),
            name: "read".to_owned(),
            arguments: json!({"path": "src/main.rs"}),
        }]);

        assert_eq!(
            sent(&conversation),
            json!([{"type": "function_call", "call_id": "call_1", "name": "read",
                    "arguments": "{\"path\":\"src/main.rs\"}"}])
        );
    }

    #[test]
    fn history_tool_answer_is_a_function_call_output() {
        let conversation = ResponsesConversation::from_history(&[ConversationItem::ToolAnswer {
            call_id: "call_1".to_owned(),
            text: "fn main() {}".to_owned(),
        }]);

        assert_eq!(
            sent(&conversation),
            json!([{"type": "function_call_output", "call_id": "call_1", "output": "fn main() {}"}])
        );
    }

    #[test]
    fn history_keeps_its_order() {
        let conversation = ResponsesConversation::from_history(&[user("first"), user("second")]);

        assert_eq!(
            sent(&conversation),
            json!([
                {"role": "user", "content": "first"},
                {"role": "user", "content": "second"},
            ])
        );
    }

    #[test]
    fn a_pushed_user_message_comes_after_the_history() {
        let mut conversation = ResponsesConversation::from_history(&[user("Hi")]);

        conversation.push(Input::UserMessage("What is 17*23?".to_owned()));

        assert_eq!(
            sent(&conversation),
            json!([
                {"role": "user", "content": "Hi"},
                {"role": "user", "content": "What is 17*23?"},
            ])
        );
    }

    #[test]
    fn a_pushed_tool_answer_is_a_function_call_output() {
        let mut conversation = ResponsesConversation::from_history(&[]);

        conversation.push(Input::ToolAnswer {
            call_id: "call_1".to_owned(),
            text: "fn main() {}".to_owned(),
        });

        assert_eq!(
            sent(&conversation),
            json!([
                {"type": "function_call_output", "call_id": "call_1", "output": "fn main() {}"},
            ])
        );
    }

    fn user(text: &str) -> ConversationItem {
        ConversationItem::User {
            text: text.to_owned(),
        }
    }

    fn sent(conversation: &ResponsesConversation) -> Value {
        serde_json::to_value(conversation.items()).unwrap()
    }
}
