//! The `read` tool on real files.

use homonto::tool::{Output, ToolError, ToolOutput, ToolResult, tools_factory};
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
async fn a_huge_file_gives_its_beginning_and_says_it_was_cut() {
    let text = format!("a{}", "ą".repeat(200_000));
    let path = concat!(env!("CARGO_TARGET_TMPDIR"), "/huge.txt");
    tokio::fs::write(path, &text).await.unwrap();

    let ToolOutput(output) = read(path).await.unwrap();

    assert!(output.starts_with("aąą"));
    assert!(output.len() < text.len(), "{} bytes", output.len());
    assert!(output.ends_with("\n[cut: the file is longer than 2000 lines or 50 KB]"));
}

#[tokio::test]
async fn a_cut_file_is_not_saved_a_second_time() {
    let path = concat!(env!("CARGO_TARGET_TMPDIR"), "/many_lines.txt");
    tokio::fs::write(path, "line\n".repeat(5000)).await.unwrap();

    let ToolOutput(output) = read(path).await.unwrap();

    assert!(output.contains("[cut: the file"), "{output}");
    assert!(!output.contains("the full output is in"), "{output}");
}

#[tokio::test]
async fn a_file_cut_by_bytes_is_not_saved_a_second_time() {
    let path = concat!(env!("CARGO_TARGET_TMPDIR"), "/one_huge_line.txt");
    tokio::fs::write(path, "a".repeat(100_000)).await.unwrap();

    let ToolOutput(output) = read(path).await.unwrap();

    assert!(output.contains("[cut: the file"), "{}", output.len());
    assert!(
        !output.contains("the full output is in"),
        "{}",
        output.len()
    );
}

#[tokio::test]
async fn a_file_of_the_size_limit_is_whole() {
    let text = "a".repeat(50 * 1024);
    let path = concat!(env!("CARGO_TARGET_TMPDIR"), "/at_the_limit.txt");
    tokio::fs::write(path, &text).await.unwrap();

    assert_eq!(read(path).await, Ok(ToolOutput(text)));
}

#[tokio::test]
async fn the_rest_of_a_huge_file_is_not_read() {
    let mut bytes = vec![b'a'; 100_000];
    bytes.push(0xff); // not UTF-8, so reading it would be an error
    let path = concat!(env!("CARGO_TARGET_TMPDIR"), "/huge_with_binary_end.txt");
    tokio::fs::write(path, &bytes).await.unwrap();

    assert!(read(path).await.is_ok());
}

async fn read(path: &str) -> ToolResult {
    let mut output = Output::default();
    tools_factory::create("read", &json!({ "path": path }))?
        .prepare()
        .await?
        .execute(&mut output)
        .await?;
    Ok(output.finish().await)
}
