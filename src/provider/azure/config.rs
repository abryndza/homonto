use std::fmt;

use reqwest::Url;

use crate::config::{self, ValueError};

const ENDPOINT_SETTING: &str = "azure_openai_endpoint";
const API_KEY_SETTING: &str = "azure_openai_key";

const RESPONSES_PATH: &str = "openai/v1/responses";

pub struct AzureConfig {
    responses_url: Url,
    api_key: String,
}

impl AzureConfig {
    /// `endpoint` is the resource URL, e.g. `https://example.openai.azure.com`.
    pub fn new(endpoint: &str, api_key: String) -> Result<Self, EndpointError> {
        let responses_url = build_responses_url(endpoint)
            .ok_or_else(|| EndpointError::NotHttpUrl(endpoint.to_owned()))?;
        Ok(Self {
            responses_url,
            api_key,
        })
    }

    pub(crate) fn load() -> Result<Self, AzureConfigError> {
        let endpoint = config::value(ENDPOINT_SETTING)?;
        let api_key = config::value(API_KEY_SETTING)?;

        Self::new(&endpoint, api_key).map_err(|source| AzureConfigError::Endpoint {
            key: ENDPOINT_SETTING,
            source,
        })
    }

    pub(crate) fn responses_url(&self) -> &Url {
        &self.responses_url
    }

    pub(crate) fn api_key(&self) -> &str {
        &self.api_key
    }
}

/// The key must not end up in logs or error messages.
impl fmt::Debug for AzureConfig {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AzureConfig")
            .field("responses_url", &self.responses_url.as_str())
            .field("api_key", &"<redacted>")
            .finish()
    }
}

/// `None` unless `endpoint` is an http(s) URL.
fn build_responses_url(endpoint: &str) -> Option<Url> {
    let mut url = Url::parse(endpoint)
        .ok()
        .filter(|url| matches!(url.scheme(), "http" | "https"))?;
    // `Url::join` would replace the last segment of an endpoint without a trailing `/`,
    // which loses the path of a gateway in front of Azure.
    url.path_segments_mut()
        .ok()?
        .pop_if_empty()
        .extend(RESPONSES_PATH.split('/'));
    Some(url)
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum EndpointError {
    #[error("not an http(s) URL: {0}")]
    NotHttpUrl(String),
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub(crate) enum AzureConfigError {
    #[error(transparent)]
    Value(#[from] ValueError),

    #[error("{key}: {source}")]
    Endpoint {
        key: &'static str,
        #[source]
        source: EndpointError,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_go_to_the_responses_api_of_an_https_endpoint() {
        let config = AzureConfig::new("https://example.openai.azure.com", "key".to_owned());

        assert_eq!(
            config.map(|config| config.responses_url().as_str().to_owned()),
            Ok("https://example.openai.azure.com/openai/v1/responses".to_owned())
        );
    }

    #[test]
    fn the_path_of_an_endpoint_is_kept_with_or_without_a_trailing_slash() {
        for endpoint in ["https://host/proxy", "https://host/proxy/"] {
            let config = AzureConfig::new(endpoint, "key".to_owned());

            assert_eq!(
                config.map(|config| config.responses_url().as_str().to_owned()),
                Ok("https://host/proxy/openai/v1/responses".to_owned()),
                "{endpoint}"
            );
        }
    }

    #[test]
    fn rejects_an_endpoint_that_is_not_http() {
        let config = AzureConfig::new("ftp://example.com", "key".to_owned());

        assert_eq!(
            config.err(),
            Some(EndpointError::NotHttpUrl("ftp://example.com".to_owned()))
        );
    }

    #[test]
    fn rejects_an_endpoint_that_is_not_a_url() {
        let config = AzureConfig::new("example.openai.azure.com", "key".to_owned());

        assert_eq!(
            config.err(),
            Some(EndpointError::NotHttpUrl(
                "example.openai.azure.com".to_owned()
            ))
        );
    }

    #[test]
    fn debug_hides_the_key() {
        let config =
            AzureConfig::new("https://example.openai.azure.com", "secret".to_owned()).unwrap();

        assert!(!format!("{config:?}").contains("secret"));
    }

    #[test]
    fn debug_shows_the_responses_url() {
        let config =
            AzureConfig::new("https://example.openai.azure.com", "secret".to_owned()).unwrap();

        assert!(
            format!("{config:?}").contains("https://example.openai.azure.com/openai/v1/responses")
        );
    }
}
