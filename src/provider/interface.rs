use async_trait::async_trait;
use futures_util::stream::BoxStream;

/// Keeps the conversation in the form its model service needs, so each request adds only
/// the items pushed since the last one.
#[async_trait]
pub trait Provider: Send {
    /// The conversation is append-only: items are pushed in order and never changed. The
    /// caller pushes every `ItemCompleted` item of a response back, before the next `stream`.
    fn push(&mut self, item: &ConversationItem);

    /// Sends the conversation with the settings given for this request only.
    /// Returns `Err` if the response fails before streaming starts.
    /// Later errors arrive in the stream, which ends after `Completed` or after the first error.
    /// Dropping the stream cancels the response; the items completed so far stay valid.
    async fn stream(&mut self, settings: &Settings<'_>) -> Result<ModelEvents, ProviderError>;
}

#[derive(Debug, Clone, Copy)]
pub struct Settings<'a> {
    /// A name only the provider understands, e.g. an Azure deployment.
    pub model: &'a str,
    pub effort: Effort,
    pub tools: &'a [&'a ToolSpec],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effort {
    Low,
    Medium,
    High,
}

pub type ModelEvents = BoxStream<'static, Result<ModelEvent, ProviderError>>;

#[derive(Debug, PartialEq, Eq)]
pub enum ModelEvent {
    /// A piece of text for live display. The full text also arrives in `ItemCompleted`.
    TextChunk(String),
    /// A piece of a reasoning summary for live display.
    ReasoningSummaryChunk(String),
    ItemCompleted(ConversationItem),
    Completed {
        usage: Usage,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConversationItem {
    User {
        text: String,
    },
    Assistant {
        text: String,
    },
    Reasoning {
        encrypted: String,
        summary: Vec<String>,
    },
    ToolCall {
        call_id: String,
        name: String,
        /// The arguments as the model wrote them: a JSON string, not yet parsed.
        arguments: String,
    },
    ToolAnswer {
        call_id: String,
        text: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolSpec {
    pub name: &'static str,
    pub description: &'static str,
    pub parameters: serde_json::Value,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Usage {
    pub input_tokens: u64,
    pub cached_input_tokens: u64,
    pub output_tokens: u64,
    pub reasoning_tokens: u64,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ProviderError {
    #[error("authentication failed: {0}")]
    Auth(String),

    #[error("rate limited: {0}")]
    RateLimited(String),

    #[error("context too long: {0}")]
    ContextTooLong(String),

    #[error("network error: {0}")]
    Network(String),

    #[error("invalid response: {0}")]
    InvalidResponse(String),
}
