//! `ResponsesClient` against fake-responses-api: how an HTTP error before the stream maps to a
//! `ProviderError`.

use std::time::Duration;

use crate::support::{answer, provider, provider_with_key, start};
use fake_responses_api::{HeaderMap, HeaderValue, Reply, StatusCode, header};
use homonto::provider::ProviderError;
use serde_json::json;

#[tokio::test]
async fn a_wrong_key_is_an_auth_error() {
    let server = start([]);
    let mut provider = provider_with_key(&server, "wrong-key");

    let (_, error) = answer(&mut provider, "Hi").await;

    assert!(
        matches!(error, Some(ProviderError::Auth { .. })),
        "{error:?}"
    );
}

#[tokio::test]
async fn forbidden_is_an_auth_error() {
    let error = http_error(StatusCode::FORBIDDEN, HeaderMap::new(), &api_error(None)).await;

    assert!(matches!(error, ProviderError::Auth { .. }), "{error:?}");
}

#[tokio::test]
async fn a_known_error_code_wins_over_the_status() {
    let body = api_error(Some("insufficient_quota"));

    let error = http_error(StatusCode::TOO_MANY_REQUESTS, HeaderMap::new(), &body).await;

    assert!(
        matches!(error, ProviderError::QuotaExceeded { .. }),
        "{error:?}"
    );
}

#[tokio::test]
async fn an_unknown_error_code_leaves_the_status_to_decide() {
    let body = api_error(Some("DeploymentNotFound"));

    let error = http_error(StatusCode::SERVICE_UNAVAILABLE, HeaderMap::new(), &body).await;

    assert!(
        matches!(error, ProviderError::Unavailable { .. }),
        "{error:?}"
    );
}

#[tokio::test]
async fn too_many_requests_is_rate_limited_for_as_long_as_retry_after_says() {
    let headers = HeaderMap::from_iter([(header::RETRY_AFTER, HeaderValue::from_static("7"))]);

    let error = http_error(StatusCode::TOO_MANY_REQUESTS, headers, &api_error(None)).await;

    assert!(
        matches!(error, ProviderError::RateLimited { retry_after: Some(after), .. }
            if after == Duration::from_secs(7)),
        "{error:?}"
    );
}

#[tokio::test]
async fn a_server_error_status_is_unavailable() {
    let error = http_error(
        StatusCode::SERVICE_UNAVAILABLE,
        HeaderMap::new(),
        &api_error(None),
    )
    .await;

    assert!(
        matches!(error, ProviderError::Unavailable { .. }),
        "{error:?}"
    );
}

#[tokio::test]
async fn another_error_is_unknown_with_the_message_of_the_api() {
    let body = api_error(Some("DeploymentNotFound"));

    let error = http_error(StatusCode::NOT_FOUND, HeaderMap::new(), &body).await;

    assert!(
        matches!(&error, ProviderError::Unknown { message } if message == "Something went wrong."),
        "{error:?}"
    );
}

#[tokio::test]
async fn an_error_body_that_is_not_json_is_unknown_with_the_body() {
    let error = http_error(StatusCode::BAD_REQUEST, HeaderMap::new(), "Bad Request").await;

    assert!(
        matches!(&error, ProviderError::Unknown { message } if message == "Bad Request"),
        "{error:?}"
    );
}

/// The error `stream` returns when the server answers with this status, headers and body.
async fn http_error(status: StatusCode, headers: HeaderMap, body: &str) -> ProviderError {
    let server = start([Reply::Json {
        status,
        headers,
        body: body.to_owned(),
    }]);
    let (_, error) = answer(&mut provider(&server), "Hi").await;
    error.unwrap()
}

/// An error body as Azure sends it, with `code` left out when `None`.
fn api_error(code: Option<&str>) -> String {
    let message = "Something went wrong.";
    let error = match code {
        Some(code) => json!({"code": code, "message": message}),
        None => json!({"message": message}),
    };
    json!({ "error": error }).to_string()
}
