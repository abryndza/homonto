//! The `read` tool on real files.

use std::time::Duration;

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
    assert!(output.ends_with("\n[cut: the file goes on at line 2]"));
}

#[tokio::test]
async fn a_file_over_the_line_limit_gives_its_first_lines_and_says_where_it_goes_on() {
    let path = concat!(env!("CARGO_TARGET_TMPDIR"), "/many_lines.txt");
    tokio::fs::write(path, "line\n".repeat(2001)).await.unwrap();

    let ToolOutput(output) = read(path).await.unwrap();

    assert_eq!(
        output,
        format!(
            "{}[cut: the file goes on at line 2001]",
            "line\n".repeat(2000)
        )
    );
}

#[tokio::test]
async fn the_rest_of_a_huge_file_is_not_read() {
    let mut bytes = vec![b'a'; 100_000];
    bytes.push(0xff); // not UTF-8, so reading it would be an error
    let path = concat!(env!("CARGO_TARGET_TMPDIR"), "/huge_with_binary_end.txt");
    tokio::fs::write(path, &bytes).await.unwrap();

    assert!(read(path).await.is_ok());
}

#[tokio::test]
async fn a_symlink_to_a_file_is_read_as_the_file() {
    let link = concat!(env!("CARGO_TARGET_TMPDIR"), "/link_to_cargo_toml");
    tokio::fs::remove_file(link).await.ok();
    tokio::fs::symlink(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml"), link)
        .await
        .unwrap();

    assert_eq!(read(link).await, read("Cargo.toml").await);
}

/// What is not a regular file is refused without being opened: opening a FIFO waits for a writer.
#[tokio::test]
async fn what_is_not_a_regular_file_is_refused_at_once() {
    let fifo = concat!(env!("CARGO_TARGET_TMPDIR"), "/read.fifo");
    tokio::fs::remove_file(fifo).await.ok();
    assert!(
        tokio::process::Command::new("mkfifo")
            .arg(fifo)
            .status()
            .await
            .unwrap()
            .success()
    );

    for path in ["src", "/dev/zero", fifo] {
        let result = tokio::time::timeout(Duration::from_secs(5), read(path)).await;

        let Ok(Err(ToolError::Failed(message))) = result else {
            panic!("{path} was not refused: {result:?}");
        };
        assert!(message.contains("not a regular file"), "{message}");
    }
}

async fn read(path: &str) -> ToolResult {
    let mut output = Output::default();
    tools_factory::create("read", &json!({ "path": path }))?
        .prepare()
        .await?
        .execute(&mut output)
        .await?;
    Ok(output.finish())
}
