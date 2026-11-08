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

fn model_event_channel() -> (ModelEventSender, ModelEventStream) {
    mpsc::channel(MODEL_EVENT_STREAM_CAPACITY)
}

#[derive(Debug, PartialEq, Eq)]
pub enum ModelEvent {
    /// A piece of text for live display. The full text also arrives in `ItemCompleted`.
    TextChunk(String),
    ItemCompleted(ResponseItem),
    Done {
        usage: Usage,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub struct Usage {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub reasoning_tokens: u64,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ProviderError {
    #[error("{0}")]
    Other(String),
}
