//! The `read` tool on real files.

use homonto::tool::{Read, ToolError, ToolExecution, ToolOutput, ToolResult};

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

async fn read(path: &str) -> ToolResult {
    let read = Box::new(Read { path: path.into() });
    read.execute().await
}
