use crate::provider::azure::api::{InputItem, Role, TypedItem};
use crate::provider::{ConversationItem, Input};

/// The conversation as input items, ready to be sent with each request.
#[derive(Debug, Default)]
pub(super) struct Conversation {
    items: Vec<InputItem>,
}

impl Conversation {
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
            arguments: arguments.clone(),
        }),
        ConversationItem::ToolAnswer { call_id, text } => {
            tool_answer(call_id.clone(), text.clone())
        }
    }
}

fn message(role: Role, content: String) -> InputItem {
    InputItem::Message { role, content }
}

fn tool_answer(call_id: String, output: String) -> InputItem {
    InputItem::Typed(TypedItem::FunctionCallOutput { call_id, output })
}
