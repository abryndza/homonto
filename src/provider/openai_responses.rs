mod config;
mod mapping;
mod wire;

pub use config::{ConfigError, OpenAiResponsesConfig};

use std::time::Duration;

use async_trait::async_trait;

use tokio::sync::mpsc;

use super::{
    MODEL_EVENT_STREAM_CAPACITY, ModelEvent, ModelEventSender, ModelEventStream, Provider,
    ProviderError,
};
use crate::{conversation::Conversation, sse::SseParser};

pub struct OpenAiResponsesProvider {
    client: reqwest::Client,
    config: OpenAiResponsesConfig,
}

impl OpenAiResponsesProvider {
    pub fn new(config: OpenAiResponsesConfig) -> Self {
        Self {
            client: reqwest::Client::new(),
            config,
        }
    }

    async fn send(&self, conversation: &Conversation) -> Result<reqwest::Response, ProviderError> {
        let request = self
            .client
            .post(format!("{}/responses", self.config.base_url))
            .header("api-key", &self.config.api_key)
            .json(&mapping::request(conversation, &self.config))
            .send();
        let response = within_idle_timeout(self.config.idle_timeout, request)
            .await?
            .map_err(|error| send_error(&error))?;

        let status = response.status();
        if status.is_success() {
            return Ok(response);
        }

        let body = match within_idle_timeout(self.config.idle_timeout, response.text()).await? {
            Ok(body) => body,
            // The status alone still classifies the error; the read error stands in for the body.
            Err(error) => error.to_string(),
        };
        Err(mapping::http_error(status, &body))
    }
}

#[async_trait]
impl Provider for OpenAiResponsesProvider {
    async fn stream(&self, conversation: &Conversation) -> Result<ModelEventStream, ProviderError> {
        let response = self.send(conversation).await?;
        let (events, stream) = mpsc::channel(MODEL_EVENT_STREAM_CAPACITY);

        tokio::spawn(forward_events(response, events, self.config.idle_timeout));

        Ok(stream)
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

async fn forward_events(
    response: reqwest::Response,
    events: ModelEventSender,
    idle_timeout: Duration,
) {
    tokio::select! {
        result = read_events(response, &events, idle_timeout) => {
            if let Err(error) = result {
                send_failure(&events, error).await;
            }
        }
        // The agent dropped the stream to cancel. Dropping `read_events` drops the
        // response, which closes the connection.
        () = events.closed() => {}
    }
}

#[expect(
    clippy::let_underscore_must_use,
    reason = "if the receiver is gone, nobody is waiting for the error"
)]
async fn send_failure(events: &ModelEventSender, error: ProviderError) {
    let _ = events.send(Err(error)).await;
}

async fn read_events(
    mut response: reqwest::Response,
    events: &ModelEventSender,
    idle_timeout: Duration,
) -> Result<(), ProviderError> {
    let mut parser = SseParser::default();

    while let Some(chunk) = next_chunk(&mut response, idle_timeout).await? {
        parser.push(chunk.as_ref());
        while let Some(sse_event) = parser.next_event() {
            let Some(event) = mapping::model_event(&sse_event.data)? else {
                continue;
            };
            let is_done = matches!(event, ModelEvent::Done { .. });
            if events.send(Ok(event)).await.is_err() || is_done {
                // Either the agent dropped the stream to cancel, or the response is complete.
                return Ok(());
            }
        }
    }

    Err(ProviderError::StreamClosed)
}

async fn next_chunk(
    response: &mut reqwest::Response,
    idle_timeout: Duration,
) -> Result<Option<impl AsRef<[u8]>>, ProviderError> {
    match within_idle_timeout(idle_timeout, response.chunk()).await? {
        Ok(chunk) => Ok(chunk),
        // A broken connection is a connection failure, unlike a clean early close
        // (`StreamClosed`), and its cause is kept for the message.
        Err(error) => Err(ProviderError::Unavailable(error_chain(&error))),
    }
}

async fn within_idle_timeout<T>(
    idle_timeout: Duration,
    future: impl Future<Output = T>,
) -> Result<T, ProviderError> {
    tokio::time::timeout(idle_timeout, future)
        .await
        .map_err(|_elapsed| ProviderError::Timeout)
}
