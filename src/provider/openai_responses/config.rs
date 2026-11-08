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
    /// An empty variable counts as missing.
    pub fn from_vars(var: impl Fn(&str) -> Result<String, VarError>) -> Result<Self, ConfigError> {
        let read = |name: &'static str| match var(name) {
            Ok(value) if value.is_empty() => Err(ConfigError::new(name, VarError::NotPresent)),
            Ok(value) => Ok(value),
            Err(source) => Err(ConfigError::new(name, source)),
        };

        Ok(Self {
            base_url: format!("{}/openai/v1", endpoint(&read(ENDPOINT_VAR)?)?),
            api_key: read(KEY_VAR)?,
            idle_timeout: DEFAULT_IDLE_TIMEOUT,
        })
    }
}

/// The endpoint without a trailing `/`, which would double the one before `openai/v1`.
fn endpoint(value: &str) -> Result<&str, ConfigError> {
    let endpoint = value.trim_end_matches('/');
    match reqwest::Url::parse(endpoint) {
        Ok(url) if matches!(url.scheme(), "http" | "https") => Ok(endpoint),
        Ok(_) | Err(_) => Err(ConfigError::new(
            ENDPOINT_VAR,
            Problem::NotHttpUrl(value.to_owned()),
        )),
    }
}

/// An environment variable the config needs is missing, empty or not valid.
#[derive(Debug, thiserror::Error)]
#[error("{name}: {problem}")]
pub struct ConfigError {
    name: &'static str,
    problem: Problem,
}

impl ConfigError {
    fn new(name: &'static str, problem: impl Into<Problem>) -> Self {
        Self {
            name,
            problem: problem.into(),
        }
    }
}

#[derive(Debug, thiserror::Error)]
enum Problem {
    #[error(transparent)]
    Var(#[from] VarError),
    #[error("not an http(s) URL: {0}")]
    NotHttpUrl(String),
}
