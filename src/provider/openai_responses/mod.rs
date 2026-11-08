//! OpenAI Responses provider.

mod config;
mod mapping;
mod wire;

pub use config::{ConfigError, OpenAiResponsesConfig};

use async_trait::async_trait;

use super::{ModelEventSender, ModelEventStream, Provider, ProviderError, model_event_channel};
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
        let response = self
            .client
            .post(format!("{}/responses", self.config.base_url))
            .header("api-key", &self.config.api_key)
            .json(&mapping::request(conversation))
            .send()
            .await
            .map_err(|error| ProviderError::Other(error.to_string()))?;

        response
            .error_for_status()
            .map_err(|error| ProviderError::Other(error.to_string()))
    }
}

#[async_trait]
impl Provider for OpenAiResponsesProvider {
    async fn stream(&self, conversation: &Conversation) -> Result<ModelEventStream, ProviderError> {
        let response = self.send(conversation).await?;
        let (events, stream) = model_event_channel();

        tokio::spawn(forward_events(response, events));

        Ok(stream)
    }
}

async fn forward_events(response: reqwest::Response, events: ModelEventSender) {
    if let Err(error) = read_events(response, &events).await {
        // Best effort: if the receiver is gone, nobody is waiting for the error.
        let _ = events.send(Err(error)).await;
    }
}

async fn read_events(
    mut response: reqwest::Response,
    events: &ModelEventSender,
) -> Result<(), ProviderError> {
    let mut parser = SseParser::default();

    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| ProviderError::Other(error.to_string()))?
    {
        for sse_event in parser.feed(&chunk) {
            let Some(event) = mapping::model_event(&sse_event.data)? else {
                continue;
            };
            if events.send(Ok(event)).await.is_err() {
                // The receiver was dropped: the agent cancelled the response.
                return Ok(());
            }
        }
    }

    Ok(())
}
