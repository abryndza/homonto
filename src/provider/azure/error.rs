use std::time::Duration;

use reqwest::StatusCode;
use reqwest::header::{HeaderMap, RETRY_AFTER};

use crate::provider::ProviderError;
use crate::provider::azure::api::{ApiError, ErrorBody, ErrorCode};

/// The error of a response that failed with `status` before the stream started.
pub(super) fn http_error(status: StatusCode, headers: &HeaderMap, body: &str) -> ProviderError {
    let error = serde_json::from_str(body).map_or_else(
        |_not_json| ApiError {
            code: None,
            message: body.to_owned(),
        },
        |ErrorBody { error }| error,
    );
    let retry_after = retry_after(headers);

    match (status.as_u16(), &error.code) {
        (401 | 403, _) => ProviderError::Auth {
            message: error.message,
        },
        (
            _,
            Some(
                ErrorCode::RateLimitExceeded
                | ErrorCode::InsufficientQuota
                | ErrorCode::ContextLengthExceeded
                | ErrorCode::ServerError,
            ),
        ) => api_error(error, retry_after),
        (429, _) => ProviderError::RateLimited {
            message: error.message,
            retry_after,
        },
        (500..=599, _) => ProviderError::Unavailable {
            message: error.message,
        },
        _ => ProviderError::Unknown {
            message: error.message,
        },
    }
}

/// The error the API names by its code, in an HTTP error or in `response.failed`.
pub(super) fn api_error(
    ApiError { code, message }: ApiError,
    retry_after: Option<Duration>,
) -> ProviderError {
    match code {
        Some(ErrorCode::RateLimitExceeded) => ProviderError::RateLimited {
            message,
            retry_after,
        },
        Some(ErrorCode::InsufficientQuota) => ProviderError::QuotaExceeded { message },
        Some(ErrorCode::ContextLengthExceeded) => ProviderError::ContextTooLong { message },
        Some(ErrorCode::ServerError) => ProviderError::Unavailable { message },
        Some(ErrorCode::Other) | None => ProviderError::Unknown { message },
    }
}

/// `retry-after` in seconds. The HTTP date form gives `None`.
fn retry_after(headers: &HeaderMap) -> Option<Duration> {
    let seconds = headers.get(RETRY_AFTER)?.to_str().ok()?.parse().ok()?;
    Some(Duration::from_secs(seconds))
}
