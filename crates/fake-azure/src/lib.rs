//! A fake Azure `OpenAI` server on localhost, so tests and manual runs of homonto spend no
//! tokens.
//!
//! The server runs on a runtime of its own, so it works the same from a plain `#[test]`, a
//! `#[tokio::test]` and the binary.

mod body;
mod responses;
mod scenario;
mod server;

/// Re-exported so callers build a `Reply` without depending on axum.
pub use axum::http::StatusCode;
pub use responses::{
    DefaultMode, GenericResponseBuilder, ResponseBuilder, ResponseBuilderKind, ToolCallMode, Usage,
};
pub use scenario::{Chunking, Reply, Scenario, Step};
pub use server::{API_KEY, FakeAzure};
