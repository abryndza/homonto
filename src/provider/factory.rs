use std::error::Error;

use crate::api::Api;
use crate::api::ResponsesApi;
use crate::model::{ConversationItem, ToolSpec};
use crate::provider::{azure, openai};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderKind {
    Azure,
    OpenAi,
}

/// Reads the provider's config each time, so it is called again with the same arguments
/// when the provider is rebuilt from the history.
pub fn create_provider(
    kind: ProviderKind,
    client: &reqwest::Client,
    system_prompt: String,
    tools: Vec<ToolSpec>,
    history: &[ConversationItem],
) -> Result<Box<dyn Api>, ConfigError> {
    let endpoint = match kind {
        ProviderKind::Azure => azure::load(),
        ProviderKind::OpenAi => openai::load(),
    }
    .map_err(|source| ConfigError::new(kind, source))?;

    Ok(Box::new(ResponsesApi::new(
        client.clone(),
        endpoint,
        system_prompt,
        tools,
        history,
    )))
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
