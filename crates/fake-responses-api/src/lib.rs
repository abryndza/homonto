//! A fake Responses API server on localhost, on Azure's path and on OpenAI's, so tests and
//! manual runs of homonto spend no tokens.
//!
//! The server runs on a runtime of its own, so it works the same from a plain `#[test]`, a
//! `#[tokio::test]` and the binary.

mod body;
mod request;
mod responses;
mod scenario;
mod server;

/// Re-exported so callers build a `Reply` without depending on axum.
pub use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
pub use request::Request;
pub use responses::{ResponseSteps, USAGE, Usage};
pub use scenario::{Chunking, Reply, Scenario, Step};
pub use server::{API_KEY, FakeResponsesApi, Record};
