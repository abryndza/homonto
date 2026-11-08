use std::time::Duration;

pub struct OpenAiResponsesConfig {
    /// The API root that `/responses` is appended to, e.g. `https://…/openai/v1`.
    pub base_url: String,
    pub api_key: String,
    /// The longest allowed gap between two chunks of a streamed response.
    pub idle_timeout: Duration,
}
