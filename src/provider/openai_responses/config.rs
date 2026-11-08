use std::{env::VarError, time::Duration};

const ENDPOINT_VAR: &str = "AZURE_OPENAI_ENDPOINT";
const KEY_VAR: &str = "AZURE_OPENAI_KEY";
/// Same default as Codex.
const DEFAULT_IDLE_TIMEOUT: Duration = Duration::from_secs(300);

pub struct OpenAiResponsesConfig {
    /// The API root that `/responses` is appended to, e.g. `https://…/openai/v1`.
    pub base_url: String,
    pub api_key: String,
    /// The longest allowed gap between two chunks of a streamed response.
    pub idle_timeout: Duration,
}

impl OpenAiResponsesConfig {
    /// Builds the config from the process environment.
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_vars(|name| std::env::var(name))
    }

    /// Builds the config from variables read by `var`, which works like [`std::env::var`].
    pub fn from_vars(var: impl Fn(&str) -> Result<String, VarError>) -> Result<Self, ConfigError> {
        let read = |name: &'static str| var(name).map_err(|source| ConfigError { name, source });

        Ok(Self {
            base_url: format!("{}/openai/v1", read(ENDPOINT_VAR)?),
            api_key: read(KEY_VAR)?,
            idle_timeout: DEFAULT_IDLE_TIMEOUT,
        })
    }
}

/// An environment variable the config needs is missing or not valid Unicode.
#[derive(Debug, thiserror::Error)]
#[error("{name}: {source}")]
pub struct ConfigError {
    name: &'static str,
    source: VarError,
}
