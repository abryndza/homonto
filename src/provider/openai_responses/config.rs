use std::time::Duration;

/// Settings of [`super::OpenAiResponsesProvider`].
#[derive(Debug, Clone)]
pub struct OpenAiResponsesConfig {
    /// Base URL; requests go to `{base_url}/responses`.
    pub base_url: String,
    pub api_key: String,
    /// Longest allowed gap between received chunks.
    pub idle_timeout: Duration,
}
