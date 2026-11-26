use std::time::Duration;

use futures_util::{StreamExt, stream};

use super::{OpenAiResponsesConfig, cursor::NextCursor, mapping, wire};
use crate::{
    provider::{ModelEvent, ModelEvents, ProviderError},
    sse::SseParser,
};

/// Sends the request and returns the events of the response, read only while the stream is
/// polled.
pub(super) async fn open(
    client: &reqwest::Client,
    config: &OpenAiResponsesConfig,
    body: &wire::Request<'_>,
    next_cursor: NextCursor,
) -> Result<ModelEvents, ProviderError> {
    let response = send(client, config, body).await?;
    Ok(model_events(response, config.idle_timeout, next_cursor))
}

async fn send(
    client: &reqwest::Client,
    config: &OpenAiResponsesConfig,
    body: &wire::Request<'_>,
) -> Result<reqwest::Response, ProviderError> {
    let request = client
        .post(format!("{}/responses", config.base_url))
        .header("api-key", &config.api_key)
        .json(body)
        .send();
    let response = within_idle_timeout(config.idle_timeout, request)
        .await?
        .map_err(|error| send_error(&error))?;

    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }

    let body = match within_idle_timeout(config.idle_timeout, response.text()).await? {
        Ok(body) => body,
        // The status alone still classifies the error; the read error stands in for the body.
        Err(error) => error.to_string(),
    };
    Err(mapping::http_error(status, &body))
}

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

/// A request that couldn't be built comes from a bad config (e.g. an API key that isn't a valid
/// header value); any other failure means the API wasn't reachable.
fn send_error(error: &reqwest::Error) -> ProviderError {
    let message = error_chain(error);
    if error.is_builder() {
        ProviderError::Other(message)
    } else {
        ProviderError::Unavailable(message)
    }
}

/// reqwest's own message hides the cause (e.g. "connection refused") in its source chain.
fn error_chain(error: &dyn std::error::Error) -> String {
    let mut message = error.to_string();
    let mut source = error.source();
    while let Some(cause) = source {
        message = format!("{message}: {cause}");
        source = cause.source();
    }
    message
}

async fn within_idle_timeout<T>(
    idle_timeout: Duration,
    future: impl Future<Output = T>,
) -> Result<T, ProviderError> {
    tokio::time::timeout(idle_timeout, future)
        .await
        .map_err(|_elapsed| ProviderError::Timeout)
}
