use std::error::Error;

use crate::api::ResponsesClient;
use crate::provider::AzureConfig;
use crate::provider::{ConversationItem, Provider, ToolSpec};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderKind {
    Azure,
}

/// Reads the provider's config each time, so it is called again with the same arguments
/// when the provider is rebuilt from the history.
pub fn create_provider(
    kind: ProviderKind,
    client: &reqwest::Client,
    system_prompt: String,
    tools: Vec<ToolSpec>,
    history: &[ConversationItem],
) -> Result<Box<dyn Provider>, ConfigError> {
    match kind {
        ProviderKind::Azure => {
            let config = AzureConfig::load().map_err(|source| ConfigError::new(kind, source))?;
            Ok(Box::new(ResponsesClient::new(
                client.clone(),
                config,
                system_prompt,
                tools,
                history,
            )))
        }
    }
}

/// The cause is boxed so that callers don't depend on the config errors of one provider.
#[derive(Debug, thiserror::Error)]
#[error("{provider:?} config: {source}")]
pub struct ConfigError {
    provider: ProviderKind,
    #[source]
    source: Box<dyn Error + Send + Sync>,
}

impl ConfigError {
    fn new(provider: ProviderKind, source: impl Error + Send + Sync + 'static) -> Self {
        Self {
            provider,
            source: Box::new(source),
        }
    }
}
