//! Where a model service takes requests and how a request proves who sends it: all a client
//! needs to know about the host of the API it speaks.

use std::fmt;

use reqwest::{RequestBuilder, Url};

use crate::config::ValueError;

pub struct Endpoint {
    /// The full URL requests are posted to.
    pub(crate) url: Url,
    pub(crate) auth: Auth,
}

/// The URL as text, not as the fields `Url` prints by default.
impl fmt::Debug for Endpoint {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Endpoint")
            .field("url", &self.url.as_str())
            .field("auth", &self.auth)
            .finish()
    }
}

/// How the key goes with each request.
#[derive(PartialEq, Eq)]
pub(crate) enum Auth {
    /// In a header of its own, e.g. Azure's `api-key`.
    Header { name: &'static str, key: String },
    /// As `Authorization: Bearer <key>`.
    Bearer(String),
}

impl Auth {
    pub(crate) fn sign(&self, request: RequestBuilder) -> RequestBuilder {
        match self {
            Self::Header { name, key } => request.header(*name, key),
            Self::Bearer(key) => request.bearer_auth(key),
        }
    }
}

/// The key must not end up in logs or error messages.
impl fmt::Debug for Auth {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Header { name, .. } => formatter
                .debug_struct("Header")
                .field("name", name)
                .field("key", &"<redacted>")
                .finish(),
            Self::Bearer(_) => formatter
                .debug_tuple("Bearer")
                .field(&"<redacted>")
                .finish(),
        }
    }
}

/// `base` with `path` appended; `base` must be an http(s) URL.
pub(crate) fn join(base: &str, path: &str) -> Result<Url, EndpointError> {
    let not_http = || EndpointError::NotHttpUrl(base.to_owned());
    let mut url = Url::parse(base)
        .ok()
        .filter(|url| matches!(url.scheme(), "http" | "https"))
        .ok_or_else(not_http)?;
    // `Url::join` would replace the last segment of a base without a trailing `/`, which
    // loses the path of a gateway in front of the service.
    url.path_segments_mut()
        .map_err(|()| not_http())?
        .pop_if_empty()
        .extend(path.split('/'));
    Ok(url)
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum EndpointError {
    #[error("not an http(s) URL: {0}")]
    NotHttpUrl(String),
}

/// Why a provider could not build its endpoint from the configuration.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub(crate) enum LoadError {
    #[error(transparent)]
    Value(#[from] ValueError),

    #[error("{name}: {source}")]
    Endpoint {
        /// What the URL is called in the error, e.g. its setting key or a label.
        name: &'static str,
        #[source]
        source: EndpointError,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_hides_a_key_sent_in_its_own_header() {
        let auth = Auth::Header {
            name: "api-key",
            key: "secret".to_owned(),
        };

        let printed = format!("{auth:?}");

        assert!(!printed.contains("secret"), "{printed}");
        assert!(printed.contains("api-key"), "{printed}");
    }

    #[test]
    fn debug_hides_a_bearer_key() {
        let auth = Auth::Bearer("secret".to_owned());

        let printed = format!("{auth:?}");

        assert!(!printed.contains("secret"), "{printed}");
    }

    #[test]
    fn debug_shows_the_url() {
        let endpoint = Endpoint {
            url: join("https://example.com", "v1/responses").expect("an https URL"),
            auth: Auth::Bearer("secret".to_owned()),
        };

        let printed = format!("{endpoint:?}");

        assert!(
            printed.contains("https://example.com/v1/responses"),
            "{printed}"
        );
        assert!(!printed.contains("secret"), "{printed}");
    }

    #[test]
    fn join_rejects_a_url_that_is_not_http() {
        assert_eq!(
            join("ftp://example.com", "responses").err(),
            Some(EndpointError::NotHttpUrl("ftp://example.com".to_owned()))
        );
    }
}
