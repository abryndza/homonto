use std::{fs, path::PathBuf};

use serde_json::{Value, json};

use harness::tool::{self, ToolError, ToolOutput};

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
    let arguments = json!({ "path": path, "offset": null, "limit": null });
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
