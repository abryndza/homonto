//! The `read` tool on real files.

use homonto::tool::{Output, ToolError, ToolOutput, ToolResult, tools_factory};
use serde_json::{Value, json};

#[tokio::test]
async fn an_existing_file_gives_its_lines_each_with_its_number() {
    let path = concat!(env!("CARGO_TARGET_TMPDIR"), "/numbered.txt");
    tokio::fs::write(path, "one\ntwo").await.unwrap();

    assert_eq!(
        read(path).await,
        Ok(ToolOutput("1\tone\n2\ttwo".to_owned()))
    );
}

#[tokio::test]
async fn an_empty_file_gives_an_empty_text() {
    let path = concat!(env!("CARGO_TARGET_TMPDIR"), "/empty.txt");
    tokio::fs::write(path, "").await.unwrap();

    assert_eq!(read(path).await, Ok(ToolOutput(String::new())));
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

    assert!(output.starts_with("1\taąą"));
    assert!(output.len() < text.len(), "{} bytes", output.len());
    assert!(output.ends_with("\n[cut: line 1 is too long to read whole]"));
}

#[tokio::test]
async fn a_file_with_many_lines_gives_the_first_2000() {
    let path = concat!(env!("CARGO_TARGET_TMPDIR"), "/many_lines.txt");
    tokio::fs::write(path, "line\n".repeat(2001)).await.unwrap();

    let ToolOutput(output) = read(path).await.unwrap();

    assert!(output.starts_with("1\tline\n2\tline\n"));
    assert!(output.ends_with("\n2000\tline\n[cut: the file goes on at line 2001]"));
}

#[tokio::test]
async fn a_read_from_an_offset_gives_the_lines_from_there() {
    let path = concat!(env!("CARGO_TARGET_TMPDIR"), "/offset.txt");
    tokio::fs::write(path, "one\ntwo\nthree\n").await.unwrap();

    let from = |line| run(json!({ "path": path, "offset": line }));
    assert_eq!(
        from(2).await,
        Ok(ToolOutput("2\ttwo\n3\tthree\n".to_owned()))
    );
    assert!(matches!(from(4).await, Err(ToolError::Failed(_))));
}

#[tokio::test]
async fn a_cut_read_from_an_offset_numbers_from_the_offset() {
    let path = concat!(env!("CARGO_TARGET_TMPDIR"), "/offset_cut.txt");
    tokio::fs::write(path, "line\n".repeat(2005)).await.unwrap();

    let ToolOutput(output) = run(json!({ "path": path, "offset": 3 })).await.unwrap();

    assert!(output.starts_with("3\tline\n4\tline\n"));
    assert!(output.ends_with("\n2002\tline\n[cut: the file goes on at line 2003]"));
}

#[tokio::test]
async fn the_numbers_do_not_count_against_the_byte_limit() {
    // 1999 lines of 127 bytes: 253 873 bytes in the file, under 256 KB, and over it with numbers.
    let line = format!("{}\n", "a".repeat(126));
    let path = concat!(env!("CARGO_TARGET_TMPDIR"), "/numbers_not_counted.txt");
    tokio::fs::write(path, line.repeat(1999)).await.unwrap();

    let ToolOutput(output) = read(path).await.unwrap();

    assert!(output.len() > 256 * 1024, "{} bytes", output.len());
    assert!(output.contains("\n1999\taaa"));
    assert!(!output.contains("[cut"));
}

#[tokio::test]
async fn what_is_not_a_regular_file_is_an_error() {
    for path in ["src", "/dev/zero"] {
        let expected = format!("{path}: not a regular file");
        assert_eq!(read(path).await, Err(ToolError::Failed(expected)));
    }
}

#[tokio::test]
async fn the_rest_of_a_huge_file_is_not_read() {
    let mut bytes = vec![b'a'; 300_000];
    bytes.push(0xff); // not UTF-8, so reading it would be an error
    let path = concat!(env!("CARGO_TARGET_TMPDIR"), "/huge_with_binary_end.txt");
    tokio::fs::write(path, &bytes).await.unwrap();

    assert!(read(path).await.is_ok());
}

async fn read(path: &str) -> ToolResult {
    run(json!({ "path": path })).await
}

async fn run(arguments: Value) -> ToolResult {
    let mut output = Output::default();
    tools_factory::create("read", &arguments)?
        .prepare()
        .await?
        .execute(&mut output)
        .await?;
    Ok(output.finish())
}
