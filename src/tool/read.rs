//! The `read` tool: the lines of a text file, numbered.

use std::io;

use async_trait::async_trait;
use serde::Deserialize;
use serde_json::json;
use tokio::{
    fs::{self, File},
    io::AsyncReadExt,
};

use super::{ToolCall, ToolError, ToolOutput, ToolSpec, parse_arguments};

pub(super) fn spec() -> ToolSpec {
    ToolSpec {
        name: "read",
        description: "Reads a text file and returns its lines, each as the line number \
                      (counted from 1), a tab and the text of the line.",
        parameters: json!({
            "type": "object",
            "properties": {
                "path": {
                    "type": "string",
                    "description": "Path of the file. A relative path starts at the working directory.",
                },
                "offset": {
                    "type": ["integer", "null"],
                    "description": "Number of lines to skip from the start of the file. \
                                    0 or null reads from the first line.",
                },
                "limit": {
                    "type": ["integer", "null"],
                    "description": "Maximum number of lines to return. 0 or null uses the default.",
                },
            },
            "required": ["path", "offset", "limit"],
            "additionalProperties": false,
        }),
    }
}

pub(super) fn build(arguments: &str) -> Result<Box<dyn ToolCall>, ToolError> {
    Ok(Box::new(Read {
        arguments: parse_arguments(arguments)?,
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReadArguments {
    path: String,
    /// Required by the schema, but without effect yet.
    #[allow(dead_code)]
    offset: Option<u64>,
    /// As `offset`.
    #[allow(dead_code)]
    limit: Option<u64>,
}

struct Read {
    arguments: ReadArguments,
}

#[async_trait]
impl ToolCall for Read {
    fn is_concurrency_safe(&self) -> bool {
        true
    }

    fn describe(&self) -> String {
        format!("read {}", self.arguments.path)
    }

    async fn run(self: Box<Self>) -> Result<ToolOutput, ToolError> {
        let path = &self.arguments.path;

        let bytes = read_regular_file(path).await?;
        let text = String::from_utf8(bytes)
            .map_err(|_| ToolError::Failed(format!("not valid UTF-8: {path}")))?;

        Ok(ToolOutput::new(number_lines(&text)))
    }
}

/// Checks the metadata before opening, so that a FIFO or a device can't block the read.
async fn read_regular_file(path: &str) -> Result<Vec<u8>, ToolError> {
    let metadata = fs::metadata(path)
        .await
        .map_err(|error| io_failure(&error, path))?;
    if !metadata.is_file() {
        return Err(ToolError::Failed(format!("not a regular file: {path}")));
    }

    let mut file = File::open(path)
        .await
        .map_err(|error| io_failure(&error, path))?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)
        .await
        .map_err(|error| io_failure(&error, path))?;

    Ok(bytes)
}

fn io_failure(error: &io::Error, path: &str) -> ToolError {
    let message = match error.kind() {
        io::ErrorKind::NotFound => format!("file not found: {path}"),
        io::ErrorKind::PermissionDenied => format!("permission denied: {path}"),
        kind => format!("could not read {path}: {kind}"),
    };
    ToolError::Failed(message)
}

fn number_lines(text: &str) -> String {
    text.lines()
        .enumerate()
        .map(|(index, line)| format!("{}\t{line}", index + 1))
        .collect::<Vec<_>>()
        .join("\n")
}
