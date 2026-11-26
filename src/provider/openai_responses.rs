mod config;
mod cursor;
mod mapping;
mod stream;
mod wire;

pub use config::{ConfigError, OpenAiResponsesConfig};
pub(super) use cursor::StoredResponse;

use std::sync::Arc;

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
}

#[async_trait]
impl Provider for OpenAiResponsesProvider {
    async fn stream(&self, request: ModelRequest<'_>) -> Result<ModelEvents, ProviderError> {
        let stored = cursor::usable(request.cursor, request.items.len(), &self.scope);
        let body = mapping::request(request, stored, &self.config);
        let next_cursor = NextCursor::new(request.items.len(), Arc::clone(&self.scope));
        stream::open(&self.client, &self.config, &body, next_cursor).await
    }
}
