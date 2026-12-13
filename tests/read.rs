//! The `read` tool on real files.

use homonto::tool::{ToolError, ToolOutput, ToolResult, tools_factory};
use serde_json::json;

#[tokio::test]
async fn an_existing_file_gives_its_text() {
    let text = include_str!("../Cargo.toml").to_owned();

    assert_eq!(read("Cargo.toml").await, Ok(ToolOutput(text)));
}

#[tokio::test]
async fn a_missing_file_is_a_tool_error_that_names_the_file() {
    let Err(ToolError::Failed(message)) = read("no/such/file.rs").await else {
        panic!("the read did not fail");
    };

    assert!(message.contains("no/such/file.rs"), "{message}");
}

#[tokio::test]
async fn a_huge_file_gives_only_its_beginning() {
    let text = format!("a{}", "ą".repeat(200_000));
    let path = concat!(env!("CARGO_TARGET_TMPDIR"), "/huge.txt");
    tokio::fs::write(path, &text).await.unwrap();

    let ToolOutput(output) = read(path).await.unwrap();

    assert!(output.starts_with("aąą"));
    assert!(output.len() < text.len(), "{} bytes", output.len());
}

async fn read(path: &str) -> ToolResult {
    let arguments = json!({ "path": path }).to_string();
    tools_factory::create("read", &arguments)?.execute().await
}
