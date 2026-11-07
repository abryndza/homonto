//! Conversation: system prompt and ordered response items.

/// What the agent owns and the provider borrows: a system prompt plus the history.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Conversation {
    pub system_prompt: String,
    pub items: Vec<ResponseItem>,
}

/// One piece of the conversation history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResponseItem {
    /// A user message created locally, so it has no id.
    User { text: String },
    /// An assistant message; `id` is the API id when it came from the API.
    Assistant { id: Option<String>, text: String },
    /// Hidden reasoning of the model; the summary is not kept.
    Reasoning {
        id: Option<String>,
        encrypted: String,
    },
}
