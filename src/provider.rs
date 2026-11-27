pub mod openai_responses;

use async_trait::async_trait;
use futures_util::stream::BoxStream;

use crate::conversation::{ResponseItem, ToolSpec};

#[async_trait]
pub trait Provider: Send + Sync {
    /// Returns `Err` if the response fails before streaming starts.
    /// Later errors arrive in the stream, which ends after `Done` or after the first error.
    /// The response is read only while the stream is polled; dropping it cancels the response.
    ///
    /// The cursor from `Done` is valid only for a history made of the request's items followed
    /// by the response's completed items, in order, with new items appended after them. A
    /// caller that changes the history in any other way passes no cursor.
    async fn stream(&self, request: ModelRequest<'_>) -> Result<ModelEvents, ProviderError>;
}

/// Borrowed only until `stream` returns.
#[derive(Clone, Copy)]
pub struct ModelRequest<'a> {
    pub system_prompt: &'a str,
    pub items: &'a [ResponseItem],
    pub tools: &'a [ToolSpec],
    pub cursor: Option<&'a ProviderCursor>,
}

/// What a provider carries from one response to the next. Only the provider can build or
/// read it; a provider that can't use the cursor it gets sends the whole history.
///
/// Code outside the module can't build a cursor:
///
/// ```compile_fail,E0423
/// use harness::provider::ProviderCursor;
///
/// let _ = ProviderCursor(todo!());
/// ```
///
/// It can't read one either:
///
/// ```compile_fail,E0616
/// use harness::provider::ProviderCursor;
///
/// fn read(cursor: ProviderCursor) {
///     let _ = cursor.0;
/// }
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderCursor(Cursor);

#[derive(Debug, Clone, PartialEq, Eq)]
enum Cursor {
    OpenAiResponses(openai_responses::StoredResponse),
}

pub type ModelEvents = BoxStream<'static, Result<ModelEvent, ProviderError>>;

#[derive(Debug, PartialEq, Eq)]
pub enum ModelEvent {
    /// A piece of text for live display. The full text also arrives in `ItemCompleted`.
    TextChunk(String),
    ItemCompleted(ResponseItem),
    /// A reasoning item can have several parts.
    ReasoningPartStarted,
    /// Carries the full text of the part that started last.
    ReasoningPartFinished(String),
    /// `cursor` is `None` from a provider that keeps no history on the service side.
    Done {
        cursor: Option<ProviderCursor>,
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
