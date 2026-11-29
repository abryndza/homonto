//! A fake Azure `OpenAI` server on localhost, so tests and manual runs of homonto spend no
//! tokens.
//!
//! The server runs on a runtime of its own, so it works the same from a plain `#[test]`, a
//! `#[tokio::test]` and the binary.

mod server;

pub use server::{API_KEY, FakeAzure};
