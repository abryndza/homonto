use std::time::Duration;

use crate::config::ENDPOINT_VARIABLE;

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
    /// Builds the config for `endpoint`, e.g. `https://example.openai.azure.com`.
    pub fn new(endpoint: String, api_key: String) -> Result<Self, ConfigError> {
        Ok(Self {
            base_url: api_root(endpoint)?,
            api_key,
            idle_timeout: DEFAULT_IDLE_TIMEOUT,
        })
    }
}

/// The API root for `value`: the endpoint without a trailing `/`, which would
/// double the one before `openai/v1`, followed by `/openai/v1`. Reuses the
/// buffer of `value`.
fn api_root(mut value: String) -> Result<String, ConfigError> {
    let len = value.trim_end_matches('/').len();
    match reqwest::Url::parse(&value[..len]) {
        Ok(url) if matches!(url.scheme(), "http" | "https") => {
            value.truncate(len);
            value.push_str("/openai/v1");
            Ok(value)
        }
        Ok(_) | Err(_) => Err(ConfigError::NotHttpUrl(value)),
    }
}

/// The endpoint is not valid.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("{ENDPOINT_VARIABLE}: not an http(s) URL: {0}")]
    NotHttpUrl(String),
}
