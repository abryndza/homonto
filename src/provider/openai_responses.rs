mod config;
mod cursor;
mod mapping;
mod stream;
mod wire;

pub use config::{ConfigError, OpenAiResponsesConfig};
pub(super) use cursor::StoredResponse;

use std::{sync::Arc, time::Duration};

use async_trait::async_trait;

use super::{ModelEvents, ModelRequest, Provider, ProviderError};
use cursor::{NextCursor, Scope};

pub struct OpenAiResponsesProvider {
    client: reqwest::Client,
    config: OpenAiResponsesConfig,
    scope: Arc<Scope>,
}

impl OpenAiResponsesProvider {
    pub fn new(config: OpenAiResponsesConfig) -> Self {
        Self {
            client: reqwest::Client::new(),
            scope: Arc::new(Scope::of(&config)),
            config,
        }
    }

    async fn send(&self, body: &wire::Request<'_>) -> Result<reqwest::Response, ProviderError> {
        let request = self
            .client
            .post(format!("{}/responses", self.config.base_url))
            .header("api-key", &self.config.api_key)
            .json(body)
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
    async fn stream(&self, request: ModelRequest<'_>) -> Result<ModelEvents, ProviderError> {
        let stored = cursor::usable(request.cursor, request.items.len(), &self.scope);
        let body = mapping::request(request, stored, &self.config);
        let response = self.send(&body).await?;

        let next_cursor = NextCursor::new(request.items.len(), Arc::clone(&self.scope));
        Ok(stream::model_events(
            response,
            self.config.idle_timeout,
            next_cursor,
        ))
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
