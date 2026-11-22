use std::time::Duration;

use futures_util::{StreamExt, stream};

use super::{cursor::NextCursor, error_chain, mapping, within_idle_timeout};
use crate::{
    provider::{ModelEvent, ModelEvents, ProviderError},
    sse::SseParser,
};

/// Reads `response` only while the stream is polled. Dropping the stream drops the response,
/// which closes the connection.
pub(super) fn model_events(
    response: reqwest::Response,
    idle_timeout: Duration,
    next_cursor: NextCursor,
) -> ModelEvents {
    let state = ResponseStream {
        response,
        parser: SseParser::default(),
        idle_timeout,
        next_cursor,
    };

    stream::unfold(Some(state), |state| async move {
        let mut state = state?;
        let result = state.next_event().await;
        let state = if ends_the_stream(&result) {
            None
        } else {
            Some(state)
        };
        Some((result, state))
    })
    .boxed()
}

struct ResponseStream {
    response: reqwest::Response,
    parser: SseParser,
    idle_timeout: Duration,
    next_cursor: NextCursor,
}

impl ResponseStream {
    /// Hands out what the parser already holds before reading more of the body.
    async fn next_event(&mut self) -> Result<ModelEvent, ProviderError> {
        loop {
            while let Some(sse_event) = self.parser.next_event() {
                if let Some(event) = mapping::model_event(&sse_event.data, &mut self.next_cursor)? {
                    return Ok(event);
                }
            }

            let chunk = next_chunk(&mut self.response, self.idle_timeout).await?;
            self.parser.push(chunk.as_ref());
        }
    }
}

async fn next_chunk(
    response: &mut reqwest::Response,
    idle_timeout: Duration,
) -> Result<impl AsRef<[u8]>, ProviderError> {
    match within_idle_timeout(idle_timeout, response.chunk()).await? {
        Ok(Some(chunk)) => Ok(chunk),
        Ok(None) => Err(ProviderError::StreamClosed),
        // A broken connection is a connection failure, unlike a clean early close
        // (`StreamClosed`), and its cause is kept for the message.
        Err(error) => Err(ProviderError::Unavailable(error_chain(&error))),
    }
}

fn ends_the_stream(result: &Result<ModelEvent, ProviderError>) -> bool {
    match result {
        Ok(ModelEvent::Done { .. }) | Err(_) => true,
        Ok(
            ModelEvent::TextChunk(_)
            | ModelEvent::ItemCompleted(_)
            | ModelEvent::ReasoningPartStarted
            | ModelEvent::ReasoningPartFinished(_),
        ) => false,
    }
}
