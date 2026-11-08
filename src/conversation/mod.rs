//! Conversation history.

/// What the agent sends to a provider: the system prompt and the history so far.
pub struct Conversation {
    pub system_prompt: String,
    pub items: Vec<ResponseItem>,
}

/// One piece of the conversation history.
#[derive(Debug, PartialEq, Eq)]
pub enum ResponseItem {
    User {
        text: String,
    },
    /// `id` is the API's id, when the item came from the API.
    Assistant {
        id: Option<String>,
        text: String,
    },
    /// The model's hidden reasoning, encrypted by the API. `id` as for `Assistant`.
    Reasoning {
        id: Option<String>,
        encrypted: String,
    },
}
