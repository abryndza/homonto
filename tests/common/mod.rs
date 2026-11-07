//! Shared support code for integration tests.
#![allow(dead_code)] // each test crate uses only part of the helpers

pub mod fake_openai;

use std::path::PathBuf;

fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

/// Raw bytes of the recorded SSE stream (transcript 1).
pub fn stream_answer_sse() -> Vec<u8> {
    std::fs::read(fixture_path("stream_answer.sse")).expect("read SSE fixture")
}

/// Recorded non-streamed answer (transcript 2).
pub fn response_answer_json() -> String {
    std::fs::read_to_string(fixture_path("response_answer.json")).expect("read JSON fixture")
}

/// Recorded function call response (transcript 3).
pub fn response_function_call_json() -> String {
    std::fs::read_to_string(fixture_path("response_function_call.json")).expect("read JSON fixture")
}
