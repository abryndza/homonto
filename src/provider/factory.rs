use crate::provider::azure::{AzureConfig, AzureConfigError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderKind {
    Azure,
}

#[derive(Debug)]
pub enum ProviderConfig {
    Azure(AzureConfig),
}

pub fn config_from_env(kind: ProviderKind) -> Result<ProviderConfig, ConfigError> {
    match kind {
        ProviderKind::Azure => Ok(ProviderConfig::Azure(AzureConfig::from_env()?)),
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error(transparent)]
    Azure(#[from] AzureConfigError),
}
