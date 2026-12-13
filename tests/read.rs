//! The `read` tool on real files.

use homonto::tool::{ToolError, ToolOutput, ToolResult, tools_factory};
use serde_json::{Value, json};

#[tokio::test]
async fn an_existing_file_gives_its_lines() {
    let path = file("lines.txt", b"a\nb\n").await;

    assert_eq!(read(&path).await, Ok(ToolOutput("1: a\n2: b\n".to_owned())));
}

#[tokio::test]
async fn offset_and_limit_choose_the_lines() {
    let path = file("page.txt", b"a\nb\nc\nd\n").await;

    let ToolOutput(output) = read_page(&path, 2, 2).await.unwrap();

    assert!(output.starts_with("2: b\n3: c\n["), "{output}");
}

#[tokio::test]
async fn a_device_without_an_end_is_an_error() {
    assert!(read("/dev/zero").await.is_err());
}

#[tokio::test]
async fn a_directory_is_an_error() {
    assert!(read("src").await.is_err());
}

#[tokio::test]
async fn a_missing_file_is_a_tool_error_that_names_the_file() {
    let Err(ToolError::Failed(message)) = read("no/such/file.rs").await else {
        panic!("the read did not fail");
    };

    assert!(message.contains("no/such/file.rs"), "{message}");
}

#[tokio::test]
async fn a_huge_file_can_be_read_page_by_page() {
    let path = file("huge.txt", &b"0123456789\n".repeat(100_000)).await;

    let ToolOutput(output) = read(&path).await.unwrap();
    let (_, next) = output.rsplit_once("offset ").unwrap();
    let next = next.trim_end_matches(']').parse().unwrap();
    let ToolOutput(next_page) = read_page(&path, next, 1).await.unwrap();

    assert!(output.contains(&format!("\n{}: 0123456789\n", next - 1)));
    assert!(next_page.starts_with(&format!("{next}: 0123456789\n")));
}

/// Creates a file for one test and returns its path.
async fn file(name: &str, content: &[u8]) -> String {
    let path = format!("{}/{name}", env!("CARGO_TARGET_TMPDIR"));
    tokio::fs::write(&path, content).await.unwrap();
    path
}

async fn read(path: &str) -> ToolResult {
    execute(json!({ "path": path })).await
}

async fn read_page(path: &str, offset: usize, limit: usize) -> ToolResult {
    execute(json!({ "path": path, "offset": offset, "limit": limit })).await
}

async fn execute(arguments: Value) -> ToolResult {
    tools_factory::create("read", arguments)?.execute().await
}
