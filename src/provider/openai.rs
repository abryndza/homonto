//! OpenAI: its own Responses API, with the key sent as a bearer token.

use crate::api::{self, Auth, Endpoint, EndpointError};
use crate::config;
use crate::provider::load_error::LoadError;

const API_KEY_SETTING: &str = "openai_api_key";

const BASE_URL: &str = "https://api.openai.com/v1";
const RESPONSES_PATH: &str = "responses";

/// `base_url` is the root of the API, e.g. `https://api.openai.com/v1`.
pub fn endpoint(base_url: &str, api_key: String) -> Result<Endpoint, EndpointError> {
    Ok(Endpoint {
        url: api::join(base_url, RESPONSES_PATH)?,
        auth: Auth::Bearer(api_key),
    })
}

pub(crate) fn load() -> Result<Endpoint, LoadError> {
    let api_key = config::value(API_KEY_SETTING)?;

    #[expect(
        clippy::expect_used,
        reason = "BASE_URL is a fixed https URL, which a test checks"
    )]
    Ok(endpoint(BASE_URL, api_key).expect("BASE_URL is an https URL"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_go_to_the_responses_api_under_the_base_url() {
        let endpoint = endpoint(BASE_URL, "key".to_owned());

        assert_eq!(
            endpoint.map(|endpoint| endpoint.url.as_str().to_owned()),
            Ok("https://api.openai.com/v1/responses".to_owned())
        );
    }

    #[test]
    fn the_key_goes_as_a_bearer_token() {
        let endpoint = endpoint("https://api.openai.com/v1", "key".to_owned());

        assert_eq!(
            endpoint.map(|endpoint| endpoint.auth),
            Ok(Auth::Bearer("key".to_owned()))
        );
    }

    #[test]
    fn the_path_of_a_base_url_is_kept_with_or_without_a_trailing_slash() {
        for base_url in ["https://host/proxy/v1", "https://host/proxy/v1/"] {
            let endpoint = endpoint(base_url, "key".to_owned());

            assert_eq!(
                endpoint.map(|endpoint| endpoint.url.as_str().to_owned()),
                Ok("https://host/proxy/v1/responses".to_owned()),
                "{base_url}"
            );
        }
    }

    #[test]
    fn rejects_a_base_url_that_is_not_http() {
        let endpoint = endpoint("ftp://example.com", "key".to_owned());

        assert_eq!(
            endpoint.err(),
            Some(EndpointError::NotHttpUrl("ftp://example.com".to_owned()))
        );
    }
}
