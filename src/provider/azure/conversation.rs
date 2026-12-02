use crate::provider::azure::api::InputItem;
use crate::provider::{ConversationItem, Input};

/// The conversation as input items, ready to be sent with each request.
#[derive(Debug, Default)]
pub(super) struct Conversation {
    items: Vec<InputItem>,
}

impl Conversation {
    pub(super) fn from_history(history: &[ConversationItem]) -> Self {
        let _ = history;
        Self::default()
    }

    pub(super) fn push(&mut self, input: Input) {
        let _ = input;
    }

    pub(super) fn items(&self) -> &[InputItem] {
        &self.items
    }
}
