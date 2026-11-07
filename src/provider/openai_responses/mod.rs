//! OpenAI Responses provider (Azure). No HTTP types appear in its public API.

use std::time::Duration;

use async_trait::async_trait;
use tokio::sync::mpsc::Sender;

use crate::conversation::Conversation;
use crate::provider::{ModelEvent, ModelEventStream, Provider, ProviderError};
use crate::sse::SseParser;

mod config;
mod errors;
mod mapping;
mod wire;

pub use config::{ConfigError, OpenAiResponsesConfig};

type EventSender = Sender<Result<ModelEvent, ProviderError>>;

#[derive(Debug)]
pub struct OpenAiResponsesProvider {
    config: OpenAiResponsesConfig,
    client: reqwest::Client,
}

impl OpenAiResponsesProvider {
    pub fn new(config: OpenAiResponsesConfig) -> Self {
        Self {
            config,
            client: reqwest::Client::new(),
        }
    }

    async fn open_stream(
        &self,
        conversation: &Conversation,
    ) -> Result<ModelEventStream, ProviderError> {
        // Serialized from the borrowed conversation before any background task starts.
        let body = mapping::request_body(conversation)?;
        let request = self
            .client
            .post(format!("{}/responses", self.config.base_url))
            .header("api-key", &self.config.api_key)
            .header("content-type", "application/json")
            .body(body)
            .send();
        // The idle timeout also covers waiting for the response headers.
        let response = tokio::time::timeout(self.config.idle_timeout, request)
            .await
            .map_err(|_| ProviderError::Timeout)?
            .map_err(|e| ProviderError::Unavailable(e.to_string()))?;
        let status = response.status();
        if !status.is_success() {
            let body = tokio::time::timeout(self.config.idle_timeout, response.text())
                .await
                .ok()
                .and_then(Result::ok)
                .unwrap_or_default();
            return Err(errors::from_http_status(status.as_u16(), &body));
        }
        let (tx, stream) = ModelEventStream::channel();
        tokio::spawn(pump(response, self.config.idle_timeout, tx));
        Ok(stream)
    }
}

#[async_trait]
impl Provider for OpenAiResponsesProvider {
    async fn stream(&self, conversation: &Conversation) -> Result<ModelEventStream, ProviderError> {
        self.open_stream(conversation).await
    }
}

/// Reads the response body, parses SSE and forwards model events until the
/// response ends, an error happens or the receiver is dropped.
async fn pump(mut response: reqwest::Response, idle_timeout: Duration, tx: EventSender) {
    let mut parser = SseParser::new();
    loop {
        // Dropping the receiver cancels the request: returning drops the response,
        // which closes the connection.
        let next = tokio::select! {
            _ = tx.closed() => return,
            next = tokio::time::timeout(idle_timeout, response.chunk()) => next,
        };
        let chunk = match next {
            Err(_) => return send_error(&tx, ProviderError::Timeout).await,
            Ok(Err(e)) => return send_error(&tx, ProviderError::Unavailable(e.to_string())).await,
            Ok(Ok(None)) => return send_error(&tx, ProviderError::StreamClosed).await,
            Ok(Ok(Some(chunk))) => chunk,
        };
        for sse in parser.feed(&chunk) {
            match mapping::map_event(&sse.data) {
                Ok(Some(event)) => {
                    let done = matches!(event, ModelEvent::Done { .. });
                    if tx.send(Ok(event)).await.is_err() || done {
                        return;
                    }
                }
                Ok(None) => {}
                Err(e) => return send_error(&tx, e).await,
            }
        }
    }
}

async fn send_error(tx: &EventSender, error: ProviderError) {
    let _ = tx.send(Err(error)).await;
}
