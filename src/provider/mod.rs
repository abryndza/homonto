//! Provider abstraction: one `stream` call, events back over a channel.

use std::future::Future;
use std::pin::Pin;

use thiserror::Error;
use tokio::sync::mpsc;

use crate::conversation::{Conversation, ResponseItem};

pub mod openai_responses;

/// Capacity of the event channel (same as Codex).
pub(crate) const EVENT_CHANNEL_CAPACITY: usize = 1600;

/// Something the model produced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelEvent {
    /// A piece of text for live display only.
    TextChunk(String),
    /// A finished item to append to the history.
    ItemCompleted(ResponseItem),
    /// The response is complete.
    Done { usage: Usage },
}

/// Token usage of one response.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Usage {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub reasoning_tokens: u64,
}

/// A failure, classified by what the caller should do about it. Transport-agnostic:
/// no third-party error types and no HTTP-specific variants. Variants with a message
/// carry the human-readable cause.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum ProviderError {
    #[error("authentication failed: {0}")]
    Auth(String),
    #[error("rate limited: {0}")]
    RateLimited(String),
    #[error("quota exceeded: {0}")]
    QuotaExceeded(String),
    #[error("context too long: {0}")]
    ContextTooLong(String),
    #[error("service unavailable: {0}")]
    Unavailable(String),
    #[error("no data from the service within the idle timeout")]
    Timeout,
    #[error("stream closed before the response was complete")]
    StreamClosed,
    #[error("response incomplete: {reason}")]
    Incomplete { reason: String },
    #[error("invalid response: {0}")]
    InvalidResponse(String),
    #[error("{0}")]
    Other(String),
}

/// Receiving end of a response. Dropping it cancels the request.
#[derive(Debug)]
pub struct ModelEventStream {
    rx: mpsc::Receiver<Result<ModelEvent, ProviderError>>,
}

impl ModelEventStream {
    pub(crate) fn channel() -> (
        mpsc::Sender<Result<ModelEvent, ProviderError>>,
        ModelEventStream,
    ) {
        let (tx, rx) = mpsc::channel(EVENT_CHANNEL_CAPACITY);
        (tx, ModelEventStream { rx })
    }

    /// Next event, or `None` when the response is over.
    pub async fn recv(&mut self) -> Option<Result<ModelEvent, ProviderError>> {
        self.rx.recv().await
    }
}

/// Boxed future returned by [`Provider::stream`].
pub type StreamFuture<'a> =
    Pin<Box<dyn Future<Output = Result<ModelEventStream, ProviderError>> + Send + 'a>>;

/// A source of model responses. Usable as `Arc<dyn Provider>`.
///
/// `stream` returns `Err` for failures before streaming starts; later failures
/// arrive in the returned stream, and nothing follows the first `Err`.
///
// TODO: the spec asks for the `async-trait` crate; it was not available offline when
// this was written. The signature below is what `#[async_trait]` expands to, so
// switching to the macro does not change callers or implementors.
pub trait Provider: Send + Sync {
    fn stream<'a>(&'a self, conversation: &'a Conversation) -> StreamFuture<'a>;
}
