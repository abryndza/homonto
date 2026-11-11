//! Model providers.

pub mod openai_responses;

use async_trait::async_trait;
use tokio::sync::mpsc;

use crate::conversation::{Conversation, ResponseItem};

/// Same default as Codex.
const MODEL_EVENT_STREAM_CAPACITY: usize = 1600;

/// Sends a conversation to a model and streams back what the model produces.
#[async_trait]
pub trait Provider: Send + Sync {
    /// Returns `Err` if the response fails before streaming starts.
    /// Later errors arrive in the stream. Dropping the stream cancels the response.
    async fn stream(&self, conversation: &Conversation) -> Result<ModelEventStream, ProviderError>;
}

pub type ModelEventStream = mpsc::Receiver<Result<ModelEvent, ProviderError>>;

type ModelEventSender = mpsc::Sender<Result<ModelEvent, ProviderError>>;

#[derive(Debug, PartialEq, Eq)]
pub enum ModelEvent {
    /// A piece of text for live display. The full text also arrives in `ItemCompleted`.
    TextChunk(String),
    ItemCompleted(ResponseItem),
    /// A part of the reasoning summary starts. A reasoning item can have several parts.
    ReasoningStarted,
    /// The part that started last is complete. Carries its full text.
    ReasoningFinished(String),
    Done {
        /// The API's id of the completed response.
        response_id: String,
        usage: Usage,
    },
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Usage {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub reasoning_tokens: u64,
}

impl std::ops::AddAssign for Usage {
    fn add_assign(&mut self, other: Self) {
        self.input_tokens += other.input_tokens;
        self.output_tokens += other.output_tokens;
        self.reasoning_tokens += other.reasoning_tokens;
    }
}

/// Why a response failed, classified by what the agent can do about it.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ProviderError {
    #[error("authentication failed: {0}")]
    Auth(String),

    #[error("rate limited: {0}")]
    RateLimited(String),

    #[error("quota exceeded: {0}")]
    QuotaExceeded(String),

    #[error("context too long: {0}")]
    ContextTooLong(String),

    #[error("model unavailable: {0}")]
    Unavailable(String),

    #[error("no data from the model within the idle timeout")]
    Timeout,

    #[error("the stream ended before the response was complete")]
    StreamClosed,

    #[error("response incomplete: {reason}")]
    Incomplete { reason: String },

    #[error("invalid response: {0}")]
    InvalidResponse(String),

    #[error("{0}")]
    Other(String),
}
