use std::time::Duration;

use thiserror::Error;

const ENDPOINT_VAR: &str = "AZURE_OPENAI_ENDPOINT";
const KEY_VAR: &str = "AZURE_OPENAI_KEY";
const DEFAULT_IDLE_TIMEOUT: Duration = Duration::from_secs(300);

/// Settings of [`super::OpenAiResponsesProvider`].
#[derive(Debug, Clone)]
pub struct OpenAiResponsesConfig {
    /// Base URL; requests go to `{base_url}/responses`.
    pub base_url: String,
    pub api_key: String,
    /// Longest allowed gap between received chunks.
    pub idle_timeout: Duration,
}

/// The environment does not hold a complete configuration.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ConfigError {
    #[error("missing environment variable {0}")]
    MissingVariable(&'static str),
}

impl OpenAiResponsesConfig {
    /// Reads `AZURE_OPENAI_ENDPOINT` (`/openai/v1` is appended) and `AZURE_OPENAI_KEY`
    /// from the process environment. The idle timeout is 300 s.
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_lookup(|name| std::env::var(name).ok())
    }

    /// Like [`Self::from_env`], but reads variables through `lookup`. An empty value
    /// counts as missing.
    pub fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let get = |name: &'static str| {
            lookup(name)
                .filter(|value| !value.is_empty())
                .ok_or(ConfigError::MissingVariable(name))
        };
        let endpoint = get(ENDPOINT_VAR)?;
        let api_key = get(KEY_VAR)?;
        Ok(Self {
            base_url: format!("{}/openai/v1", endpoint.trim_end_matches('/')),
            api_key,
            idle_timeout: DEFAULT_IDLE_TIMEOUT,
        })
    }
}
