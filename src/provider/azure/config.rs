use std::fmt;

use reqwest::Url;

use crate::config::{self, ValueError};

const ENDPOINT_SETTING: &str = "azure_openai_endpoint";
const API_KEY_SETTING: &str = "azure_openai_key";

pub(crate) struct AzureConfig {
    endpoint: Url,
    api_key: String,
}

impl AzureConfig {
    /// `endpoint` is the resource URL, e.g. `https://example.openai.azure.com`.
    pub(crate) fn new(endpoint: &str, api_key: String) -> Result<Self, EndpointError> {
        Ok(Self {
            endpoint: http_url(endpoint)?,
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

    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "AzureProvider reads it once stream is implemented"
        )
    )]
    pub(crate) fn endpoint(&self) -> &Url {
        &self.endpoint
    }

    #[expect(
        dead_code,
        reason = "AzureProvider reads it once stream is implemented"
    )]
    pub(crate) fn api_key(&self) -> &str {
        &self.api_key
    }
}

/// The key must not end up in logs or error messages.
impl fmt::Debug for AzureConfig {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AzureConfig")
            .field("endpoint", &self.endpoint.as_str())
            .field("api_key", &"<redacted>")
            .finish()
    }
}

fn http_url(value: &str) -> Result<Url, EndpointError> {
    match Url::parse(value) {
        Ok(url) if matches!(url.scheme(), "http" | "https") => Ok(url),
        Ok(_) | Err(_) => Err(EndpointError::NotHttpUrl(value.to_owned())),
    }
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub(crate) enum EndpointError {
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
    fn accepts_an_https_endpoint() {
        let config = AzureConfig::new("https://example.openai.azure.com", "key".to_owned());

        assert_eq!(
            config.map(|config| config.endpoint().as_str().to_owned()),
            Ok("https://example.openai.azure.com/".to_owned())
        );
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
}
