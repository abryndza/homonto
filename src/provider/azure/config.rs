use std::env::{self, VarError};
use std::fmt;

use reqwest::Url;

const ENDPOINT_VARIABLE: &str = "AZURE_OPENAI_ENDPOINT";
const KEY_VARIABLE: &str = "AZURE_OPENAI_KEY";

#[derive(Clone)]
pub struct AzureConfig {
    endpoint: Url,
    api_key: String,
}

impl AzureConfig {
    /// `endpoint` is the resource URL, e.g. `https://example.openai.azure.com`.
    pub fn new(endpoint: &str, api_key: String) -> Result<Self, EndpointError> {
        Ok(Self {
            endpoint: http_url(endpoint)?,
            api_key,
        })
    }

    pub fn from_env() -> Result<Self, AzureConfigError> {
        from_variables(env::var)
    }

    pub fn endpoint(&self) -> &Url {
        &self.endpoint
    }

    pub fn api_key(&self) -> &str {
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

fn from_variables(
    read: impl Fn(&'static str) -> Result<String, VarError>,
) -> Result<AzureConfig, AzureConfigError> {
    let variable = |name| read(name).map_err(|source| AzureConfigError::Variable { name, source });

    let endpoint = variable(ENDPOINT_VARIABLE)?;
    let api_key = variable(KEY_VARIABLE)?;

    AzureConfig::new(&endpoint, api_key).map_err(|source| AzureConfigError::Endpoint {
        name: ENDPOINT_VARIABLE,
        source,
    })
}

fn http_url(value: &str) -> Result<Url, EndpointError> {
    match Url::parse(value) {
        Ok(url) if matches!(url.scheme(), "http" | "https") => Ok(url),
        Ok(_) | Err(_) => Err(EndpointError::NotHttpUrl(value.to_owned())),
    }
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum EndpointError {
    #[error("not an http(s) URL: {0}")]
    NotHttpUrl(String),
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum AzureConfigError {
    #[error("{name}: {source}")]
    Variable {
        name: &'static str,
        #[source]
        source: VarError,
    },

    #[error("{name}: {source}")]
    Endpoint {
        name: &'static str,
        #[source]
        source: EndpointError,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    fn variables(
        pairs: &[(&'static str, &'static str)],
    ) -> impl Fn(&'static str) -> Result<String, VarError> {
        let pairs = pairs.to_vec();
        move |name| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_owned())
                .ok_or(VarError::NotPresent)
        }
    }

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
    fn reads_endpoint_and_key_from_their_variables() {
        let read = variables(&[
            (ENDPOINT_VARIABLE, "https://example.openai.azure.com"),
            (KEY_VARIABLE, "secret"),
        ]);

        let config = from_variables(read).unwrap();

        assert_eq!(
            config.endpoint().host_str(),
            Some("example.openai.azure.com")
        );
        assert_eq!(config.api_key(), "secret");
    }

    #[test]
    fn names_the_missing_variable() {
        let read = variables(&[(ENDPOINT_VARIABLE, "https://example.openai.azure.com")]);

        let error = from_variables(read).unwrap_err();

        assert_eq!(
            error.to_string(),
            "AZURE_OPENAI_KEY: environment variable not found"
        );
    }

    #[test]
    fn names_the_variable_with_a_bad_endpoint() {
        let read = variables(&[(ENDPOINT_VARIABLE, "not a url"), (KEY_VARIABLE, "secret")]);

        let error = from_variables(read).unwrap_err();

        assert_eq!(
            error.to_string(),
            "AZURE_OPENAI_ENDPOINT: not an http(s) URL: not a url"
        );
    }

    #[test]
    fn debug_hides_the_key() {
        let config =
            AzureConfig::new("https://example.openai.azure.com", "secret".to_owned()).unwrap();

        assert!(!format!("{config:?}").contains("secret"));
    }
}
