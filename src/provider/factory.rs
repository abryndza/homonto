use crate::provider::azure::{AzureConfig, AzureConfigError, AzureProvider};
use crate::provider::{ConversationItem, Provider};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderKind {
    Azure,
}

#[derive(Debug, Clone)]
pub enum ProviderConfig {
    Azure(AzureConfig),
}

pub fn config_from_env(kind: ProviderKind) -> Result<ProviderConfig, ConfigError> {
    match kind {
        ProviderKind::Azure => Ok(ProviderConfig::Azure(AzureConfig::from_env()?)),
    }
}

/// Called again with the same config when the provider is rebuilt from the history.
pub fn create_provider(
    config: &ProviderConfig,
    client: &reqwest::Client,
    system_prompt: &'static str,
    history: &[ConversationItem],
) -> Box<dyn Provider> {
    match config {
        ProviderConfig::Azure(azure) => Box::new(AzureProvider::new(
            client.clone(),
            azure.clone(),
            system_prompt,
            history,
        )),
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error(transparent)]
    Azure(#[from] AzureConfigError),
}
