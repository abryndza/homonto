//! Classification of OpenAI failures into [`ProviderError`]. HTTP status codes and
//! wire error codes are only ever seen here.

use crate::provider::ProviderError;

/// Classifies an error reported inside the stream by its `error.code`.
pub(super) fn from_error_code(code: Option<&str>, message: &str) -> ProviderError {
    let message = message.to_string();
    match code {
        Some("rate_limit_exceeded") => ProviderError::RateLimited(message),
        Some("insufficient_quota") => ProviderError::QuotaExceeded(message),
        Some("context_length_exceeded") => ProviderError::ContextTooLong(message),
        _ => ProviderError::Other(message),
    }
}

/// Classifies a non-2xx HTTP response. `body` is the response body text. A known
/// error code in the body (`error.code` or top-level `code`) wins over the status.
pub(super) fn from_http_status(status: u16, body: &str) -> ProviderError {
    let message = format!("HTTP {status}: {}", body.trim());
    match body_error_code(body).as_deref() {
        Some("rate_limit_exceeded") => return ProviderError::RateLimited(message),
        Some("insufficient_quota") => return ProviderError::QuotaExceeded(message),
        Some("context_length_exceeded") => return ProviderError::ContextTooLong(message),
        _ => {}
    }
    match status {
        401 | 403 => ProviderError::Auth(message),
        429 => ProviderError::RateLimited(message),
        500..=599 => ProviderError::Unavailable(message),
        _ => ProviderError::Other(message),
    }
}

/// The `error.code` of a JSON error body, else its top-level `code`.
fn body_error_code(body: &str) -> Option<String> {
    let json: serde_json::Value = serde_json::from_str(body).ok()?;
    json.pointer("/error/code")
        .or_else(|| json.get("code"))
        .and_then(|code| code.as_str())
        .map(str::to_string)
}
