//! Azure: the Responses API of one Azure resource, with its key in the `api-key` header.

use crate::config;
use crate::provider::endpoint::{self, Auth, Endpoint, EndpointError, LoadError};

const ENDPOINT_SETTING: &str = "azure_openai_endpoint";
const API_KEY_SETTING: &str = "azure_openai_key";

const RESPONSES_PATH: &str = "openai/v1/responses";

/// `resource_url` is the URL of the resource, e.g. `https://example.openai.azure.com`.
pub fn endpoint(resource_url: &str, api_key: String) -> Result<Endpoint, EndpointError> {
    Ok(Endpoint {
        url: endpoint::join(resource_url, RESPONSES_PATH)?,
        auth: Auth::Header {
            name: "api-key",
            key: api_key,
        },
    })
}

pub(crate) fn load() -> Result<Endpoint, LoadError> {
    let resource_url = config::value(ENDPOINT_SETTING)?;
    let api_key = config::value(API_KEY_SETTING)?;

    endpoint(&resource_url, api_key).map_err(|source| LoadError::Endpoint {
        name: ENDPOINT_SETTING,
        source,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::Auth;

    #[test]
    fn requests_go_to_the_responses_api_of_the_resource() {
        let endpoint = endpoint("https://example.openai.azure.com", "key".to_owned());

        assert_eq!(
            endpoint.map(|endpoint| endpoint.url.as_str().to_owned()),
            Ok("https://example.openai.azure.com/openai/v1/responses".to_owned())
        );
    }

    #[test]
    fn the_key_goes_in_the_api_key_header() {
        let endpoint = endpoint("https://example.openai.azure.com", "key".to_owned());

        assert_eq!(
            endpoint.map(|endpoint| endpoint.auth),
            Ok(Auth::Header {
                name: "api-key",
                key: "key".to_owned()
            })
        );
    }

    #[test]
    fn the_path_of_an_endpoint_is_kept_with_or_without_a_trailing_slash() {
        for resource_url in ["https://host/proxy", "https://host/proxy/"] {
            let endpoint = endpoint(resource_url, "key".to_owned());

            assert_eq!(
                endpoint.map(|endpoint| endpoint.url.as_str().to_owned()),
                Ok("https://host/proxy/openai/v1/responses".to_owned()),
                "{resource_url}"
            );
        }
    }

    #[test]
    fn rejects_an_endpoint_that_is_not_http() {
        let endpoint = endpoint("ftp://example.com", "key".to_owned());

        assert_eq!(
            endpoint.err(),
            Some(EndpointError::NotHttpUrl("ftp://example.com".to_owned()))
        );
    }

    #[test]
    fn rejects_an_endpoint_that_is_not_a_url() {
        let endpoint = endpoint("example.openai.azure.com", "key".to_owned());

        assert_eq!(
            endpoint.err(),
            Some(EndpointError::NotHttpUrl(
                "example.openai.azure.com".to_owned()
            ))
        );
    }
}
