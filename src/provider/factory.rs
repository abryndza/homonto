use crate::provider::azure::{AzureConfig, AzureConfigError, AzureProvider};
use crate::provider::{ConversationItem, Provider};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderKind {
    Azure,
}

/// Reads the provider's config each time, so it is called again with the same arguments
/// when the provider is rebuilt from the history.
pub fn create_provider(
    kind: ProviderKind,
    client: &reqwest::Client,
    system_prompt: &'static str,
    history: &[ConversationItem],
) -> Result<Box<dyn Provider>, ConfigError> {
    match kind {
        ProviderKind::Azure => {
            let config = AzureConfig::load()?;
            Ok(Box::new(AzureProvider::new(
                client.clone(),
                config,
                system_prompt,
                history,
            )))
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error(transparent)]
    Azure(#[from] AzureConfigError),
}
