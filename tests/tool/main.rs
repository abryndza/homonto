#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "test helpers fail the test by panicking"
)]

use std::{fs, path::PathBuf};

use serde_json::{Value, json};

use harness::tool::{self, ToolError, ToolOutput};

/// The documented limit of one read: about 256 KB.
const BYTE_LIMIT: usize = 256 * 1024;

#[tokio::test]
async fn read_returns_the_lines_numbered_from_1_as_number_tab_text() {
    let path = file_with("numbered.txt", "first\nsecond\n\nfourth\n");

    let output = read(&path).await;

    assert_eq!(
        output,
        Ok(ToolOutput::new("1\tfirst\n2\tsecond\n3\t\n4\tfourth"))
    );
}

#[tokio::test]
async fn read_of_an_empty_file_returns_an_empty_output() {
    let path = file_with("empty.txt", "");

    assert_eq!(read(&path).await, Ok(ToolOutput::new("")));
}

#[tokio::test]
async fn read_of_a_missing_file_fails_with_the_path_as_given() {
    let path = scratch_dir().join("missing.txt");

    assert_eq!(
        read(&path).await,
        Err(ToolError::Failed(format!(
            "file not found: {}",
            path.display()
        )))
    );
}

#[tokio::test]
async fn read_of_a_directory_fails_because_it_is_not_a_regular_file() {
    let path = scratch_dir();

    assert_eq!(
        read(&path).await,
        Err(ToolError::Failed(format!(
            "not a regular file: {}",
            path.display()
        )))
    );
}

#[cfg(unix)]
#[tokio::test]
async fn read_of_an_unreadable_file_fails_with_permission_denied() {
    use std::os::unix::fs::PermissionsExt;
    let path = file_with("unreadable.txt", "secret");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).expect("chmod");

    let result = read(&path).await;
    // Restore the mode so the next run can overwrite the fixture.
    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).expect("chmod back");

    // Root ignores file modes, so the read succeeds there.
    if result.is_ok() {
        return;
    }
    assert_eq!(
        result,
        Err(ToolError::Failed(format!(
            "permission denied: {}",
            path.display()
        )))
    );
}

#[tokio::test]
async fn read_of_a_file_that_is_not_utf8_fails() {
    let path = scratch_dir().join("binary.bin");
    fs::write(&path, [0xff, 0xfe, 0x00]).expect("writable scratch dir");

    assert_eq!(
        read(&path).await,
        Err(ToolError::Failed(format!(
            "not valid UTF-8: {}",
            path.display()
        )))
    );
}

#[tokio::test]
async fn read_skips_offset_lines_and_keeps_the_numbers_of_the_file() {
    let path = file_with("offset.txt", "a\nb\nc\nd\n");

    let output = read_part(&path, json!(2), json!(null)).await;

    assert_eq!(output, Ok(ToolOutput::new("3\tc\n4\td")));
}

#[tokio::test]
async fn read_treats_zero_offset_and_zero_limit_as_unset() {
    let path = file_with("zeros.txt", "a\nb\n");

    let output = read_part(&path, json!(0), json!(0)).await;

    assert_eq!(output, Ok(ToolOutput::new("1\ta\n2\tb")));
}

#[tokio::test]
async fn read_of_a_file_over_the_default_limit_continues_with_the_offset_from_the_notice() {
    let text: String = (1..=2001).map(|n| format!("line {n}\n")).collect();
    let path = file_with("long.txt", &text);

    let first = read_part(&path, json!(null), json!(null)).await;
    let second = read_part(&path, json!(2000), json!(null)).await;

    let Ok(first) = first else {
        panic!("first read failed");
    };
    assert!(first.text().starts_with("1\tline 1\n"));
    assert!(first.text().ends_with(
        "2000\tline 2000\n[Cut at the limit of 2000 lines. Continue with offset 2000.]"
    ));
    assert_eq!(second, Ok(ToolOutput::new("2001\tline 2001")));
}

#[tokio::test]
async fn read_of_a_big_file_returns_the_start_with_a_notice() {
    let text = "0123456789\n".repeat(100_000);
    let path = file_with("big.txt", &text);

    let Ok(output) = read_part(&path, json!(null), json!(100_000)).await else {
        panic!("read failed");
    };

    assert!(output.text().len() < 500_000);
    assert!(output.text().contains("bytes. Continue with offset "));
}

#[tokio::test]
async fn read_with_an_offset_deep_in_a_big_file_reaches_the_end_of_it() {
    let text: String = (1..=100_000).map(|n| format!("line {n}\n")).collect();
    let path = file_with("deep.txt", &text);

    let output = read_part(&path, json!(99_999), json!(null)).await;

    assert_eq!(output, Ok(ToolOutput::new("100000\tline 100000")));
}

#[tokio::test]
async fn read_with_an_offset_at_the_end_of_the_file_fails_with_the_number_of_lines() {
    let path = file_with("end.txt", "a\nb\n");

    let output = read_part(&path, json!(2), json!(null)).await;

    assert_eq!(
        output,
        Err(ToolError::Failed(format!(
            "offset 2 is at or after the end of the file, which has 2 lines: {}",
            path.display()
        )))
    );
}

#[tokio::test]
async fn read_with_an_offset_after_the_end_reports_the_real_number_of_lines() {
    let path = file_with("after.txt", "a\nb\nc");

    let output = read_part(&path, json!(10), json!(null)).await;

    assert_eq!(
        output,
        Err(ToolError::Failed(format!(
            "offset 10 is at or after the end of the file, which has 3 lines: {}",
            path.display()
        )))
    );
}

#[tokio::test]
async fn read_of_an_empty_file_with_a_positive_offset_fails() {
    let path = file_with("empty_offset.txt", "");

    let output = read_part(&path, json!(1), json!(null)).await;

    assert_eq!(
        output,
        Err(ToolError::Failed(format!(
            "offset 1 is at or after the end of the file, which has 0 lines: {}",
            path.display()
        )))
    );
}

#[tokio::test]
async fn read_cuts_at_the_given_limit_with_the_offset_to_continue() {
    let path = file_with("limit.txt", "a\nb\nc\n");

    let output = read_part(&path, json!(null), json!(2)).await;

    assert_eq!(
        output,
        Ok(ToolOutput::new(
            "1\ta\n2\tb\n[Cut at the limit of 2 lines. Continue with offset 2.]"
        ))
    );
}

#[tokio::test]
async fn read_of_exactly_the_limit_of_lines_is_not_cut() {
    let path = file_with("exact.txt", "a\nb\n");

    let output = read_part(&path, json!(null), json!(2)).await;

    assert_eq!(output, Ok(ToolOutput::new("1\ta\n2\tb")));
}

#[tokio::test]
async fn read_of_a_file_over_the_byte_limit_ends_at_the_last_whole_line() {
    let text = format!("{}\n", "x".repeat(99)).repeat(BYTE_LIMIT / 100 + 2);
    let path = file_with("bytes.txt", &text);

    let Ok(output) = read_part(&path, json!(null), json!(usize::MAX)).await else {
        panic!("read failed");
    };

    let shown = BYTE_LIMIT / 100;
    assert!(output.text().ends_with(&format!(
        "\n[Cut at the limit of {BYTE_LIMIT} bytes. Continue with offset {shown}.]"
    )));
    assert_eq!(output.text().lines().count(), shown + 1);
}

#[tokio::test]
async fn read_of_a_character_split_by_the_byte_limit_is_not_an_error() {
    let text = format!("a\nx{}", "ł".repeat(BYTE_LIMIT));
    let path = file_with("split.txt", &text);

    let Ok(output) = read_part(&path, json!(null), json!(usize::MAX)).await else {
        panic!("read failed");
    };

    assert!(output.text().starts_with("1\ta\n[Cut at the limit"));
}

#[tokio::test]
async fn read_of_a_single_line_over_the_byte_limit_shows_it_cut() {
    let path = file_with("single.txt", &"x".repeat(BYTE_LIMIT + 1));

    let Ok(output) = read_part(&path, json!(null), json!(usize::MAX)).await else {
        panic!("read failed");
    };

    assert!(
        output
            .text()
            .starts_with(&format!("1\t{}\n[Cut", "x".repeat(BYTE_LIMIT)))
    );
    assert!(output.text().ends_with("Continue with offset 1.]"));
}

#[test]
fn unknown_tool_is_rejected_with_its_name() {
    assert_eq!(
        build_error("grep", "{}"),
        ToolError::UnknownTool("grep".to_owned())
    );
}

#[test]
fn arguments_without_the_path_are_invalid() {
    let error = build_error("read", r#"{"offset":null,"limit":null}"#);

    assert!(matches!(&error, ToolError::InvalidArguments(message) if message.contains("path")));
}

#[test]
fn arguments_with_an_unknown_field_are_invalid() {
    let error = build_error(
        "read",
        r#"{"path":"a","offset":null,"limit":null,"mode":"x"}"#,
    );

    assert!(
        matches!(&error, ToolError::InvalidArguments(message) if message.contains("unknown field"))
    );
}

#[test]
fn arguments_that_are_not_json_are_invalid() {
    let error = build_error("read", "{\"path\":");

    assert!(matches!(error, ToolError::InvalidArguments(_)));
}

#[test]
fn read_describes_itself_with_its_path_and_is_concurrency_safe() {
    let Ok(call) = tool::build(
        "read",
        r#"{"path":"src/main.rs","offset":null,"limit":null}"#,
    ) else {
        panic!("valid arguments");
    };

    assert_eq!(call.describe(), "read src/main.rs");
    assert!(call.is_concurrency_safe());
}

#[test]
fn every_specification_can_be_built_by_the_factory() {
    for spec in tool::specs() {
        let arguments = arguments_for(&spec.parameters);

        let built = tool::build(spec.name, &arguments.to_string());

        assert!(
            built.is_ok(),
            "{} was not built from {arguments}",
            spec.name
        );
    }
}

#[test]
fn every_specification_lists_all_its_properties_as_required_for_strict_mode() {
    for spec in tool::specs() {
        let mut properties: Vec<&String> = spec.parameters["properties"]
            .as_object()
            .expect("properties object")
            .keys()
            .collect();
        let mut required: Vec<&str> = spec.parameters["required"]
            .as_array()
            .expect("required array")
            .iter()
            .filter_map(Value::as_str)
            .collect();
        properties.sort();
        required.sort();

        assert_eq!(properties, required, "{}", spec.name);
        assert_eq!(spec.parameters["additionalProperties"], json!(false));
    }
}

/// Arguments that follow the schema: a short string for each string, `null` for the rest.
fn arguments_for(parameters: &Value) -> Value {
    let properties = parameters["properties"].as_object().expect("properties");
    properties
        .iter()
        .map(|(name, schema)| {
            let value = if schema["type"] == json!("string") {
                json!("a")
            } else {
                Value::Null
            };
            (name.clone(), value)
        })
        .collect()
}

async fn read(path: &std::path::Path) -> Result<ToolOutput, ToolError> {
    read_part(path, json!(null), json!(null)).await
}

async fn read_part(
    path: &std::path::Path,
    offset: Value,
    limit: Value,
) -> Result<ToolOutput, ToolError> {
    let arguments = json!({ "path": path, "offset": offset, "limit": limit });
    match tool::build("read", &arguments.to_string()) {
        Ok(call) => call.run().await,
        Err(error) => Err(error),
    }
}

fn build_error(name: &str, arguments: &str) -> ToolError {
    match tool::build(name, arguments) {
        Ok(call) => panic!("expected an error, built {}", call.describe()),
        Err(error) => error,
    }
}

fn scratch_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
}

/// Writes a file with a name only this test uses, so tests can run in parallel.
fn file_with(name: &str, content: &str) -> PathBuf {
    let path = scratch_dir().join(name);
    fs::write(&path, content).expect("writable scratch dir");
    path
}
