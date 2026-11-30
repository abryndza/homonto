use std::error::Error;
use std::time::Duration;

use async_trait::async_trait;
use futures_util::stream::BoxStream;

/// Keeps the conversation in the form its model service needs, so each request adds only
/// what is new since the last one. The conversation is append-only.
#[async_trait]
pub trait Provider: Send {
    fn push(&mut self, input: Input);

    /// Sends the conversation with the model and effort given for this request only. `model`
    /// is a name only the provider understands, e.g. an Azure deployment.
    /// Returns `Err` if the response fails before streaming starts.
    /// Later errors arrive in the stream, which ends after `Completed` or after the first error.
    /// Each completed item is in the conversation before its `ItemCompleted` arrives. Dropping
    /// the stream cancels the response and keeps the items completed so far.
    async fn stream<'a>(
        &'a mut self,
        model: &str,
        effort: Effort,
    ) -> Result<ModelEvents<'a>, ProviderError>;
}

/// What the caller adds to the conversation. The model's own items come from `stream`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    UserMessage(String),
    ToolAnswer { call_id: String, text: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effort {
    Low,
    Medium,
    High,
}

pub type ModelEvents<'a> = BoxStream<'a, Result<ModelEvent, ProviderError>>;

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

/// A piece of the conversation that any provider understands. Data that only one model
/// service can read, such as encrypted reasoning, stays inside its provider.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConversationItem {
    User {
        text: String,
    },
    Assistant {
        text: String,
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

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Usage {
    pub input_tokens: u64,
    pub cached_input_tokens: u64,
    pub output_tokens: u64,
    pub reasoning_tokens: u64,
}

/// Why a response failed, one variant per thing the caller can do about it.
/// Causes are boxed so that callers don't depend on the HTTP or JSON crate of one provider.
#[derive(Debug, thiserror::Error)]
pub enum ProviderError {
    #[error("authentication failed: {message}")]
    Auth { message: String },

    #[error("quota exceeded: {message}")]
    QuotaExceeded { message: String },

    #[error("rate limited: {message}")]
    RateLimited {
        message: String,
        retry_after: Option<Duration>,
    },

    #[error("context too long: {message}")]
    ContextTooLong { message: String },

    /// The model service answered 5xx or said the model is overloaded. The caller can't tell
    /// the whole service from one model, and in both cases the action is to try again.
    #[error("model service unavailable: {message}")]
    Unavailable { message: String },

    #[error("network error: {source}")]
    Network {
        #[source]
        source: Box<dyn Error + Send + Sync>,
    },

    /// The stream ended cleanly without `Completed`. The caller can try again.
    #[error("stream ended before the response was complete")]
    StreamClosed,

    /// The model sent nothing for too long. The caller can try again.
    #[error("no data from the model for too long")]
    Timeout,

    #[error("response incomplete: {reason}")]
    Incomplete { reason: String },

    #[error("invalid response: {source}")]
    InvalidResponse {
        #[source]
        source: Box<dyn Error + Send + Sync>,
    },

    /// An error from the model service that fits no other variant.
    #[error("model service error: {message}")]
    Unknown { message: String },
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::*;

    #[test]
    fn network_error_keeps_its_cause() {
        let cause = io::Error::from(io::ErrorKind::ConnectionReset);

        let error = ProviderError::Network {
            source: Box::new(cause),
        };

        let kind = error
            .source()
            .and_then(|source| source.downcast_ref::<io::Error>())
            .map(io::Error::kind);
        assert_eq!(kind, Some(io::ErrorKind::ConnectionReset));
    }

    #[test]
    fn invalid_response_keeps_its_cause() {
        let cause = serde_json::from_str::<serde_json::Value>("{").unwrap_err();

        let error = ProviderError::InvalidResponse {
            source: Box::new(cause),
        };

        let cause = error
            .source()
            .and_then(|source| source.downcast_ref::<serde_json::Error>());
        assert!(cause.is_some(), "{error:?}");
    }
}
