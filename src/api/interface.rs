use async_trait::async_trait;
use futures_util::stream::BoxStream;

use crate::model::{Effort, Input, ModelEvent, ProviderError};

/// Keeps the conversation in the form its model service needs, so each request adds only
/// what is new since the last one. The conversation is append-only.
///
/// Every provider needs the tests in `tests/responses/tool_calls.rs`: the compiler can't check that the
/// arguments of a tool call were unpacked correctly.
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

pub type ModelEvents<'a> = BoxStream<'a, Result<ModelEvent, ProviderError>>;
