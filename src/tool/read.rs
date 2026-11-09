//! The `read` tool: the lines of a text file, numbered.

use std::io;

use async_trait::async_trait;
use serde::Deserialize;
use serde_json::json;
use tokio::{
    fs::{self, File},
    io::{AsyncBufRead, AsyncBufReadExt, AsyncReadExt, BufReader},
};

use super::lines::{BYTE_LIMIT, number_lines};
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
    offset: Option<u64>,
    limit: Option<u64>,
}

impl ReadArguments {
    fn offset(&self) -> usize {
        saturating_usize(self.offset.unwrap_or(0))
    }

    /// The model may send 0 for an unset limit.
    fn limit(&self) -> usize {
        match self.limit {
            None | Some(0) => DEFAULT_LIMIT,
            Some(limit) => saturating_usize(limit),
        }
    }
}

const DEFAULT_LIMIT: usize = 2000;

fn saturating_usize(number: u64) -> usize {
    usize::try_from(number).unwrap_or(usize::MAX)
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

        let offset = self.arguments.offset();

        let window = read_window(path, offset).await?;
        if window.bytes.is_empty() && offset > 0 {
            return Err(ToolError::Failed(format!(
                "offset {offset} is at or after the end of the file, which has {} lines: {path}",
                window.skipped
            )));
        }
        let text = number_lines(&window.bytes, offset, self.arguments.limit())
            .map_err(|_| ToolError::Failed(format!("not valid UTF-8: {path}")))?;

        Ok(ToolOutput::new(text))
    }
}

/// The part of a file that can be shown.
struct Window {
    /// How many lines were skipped, fewer than asked for when the file is shorter.
    skipped: usize,
    /// The bytes after the skipped lines, one byte more than the byte limit at most.
    bytes: Vec<u8>,
}

/// Checks the metadata before opening, so that a FIFO or a device can't block the read.
/// Skipping lines does not keep them, so any line of a big file can be reached with an offset.
async fn read_window(path: &str, offset: usize) -> Result<Window, ToolError> {
    let metadata = fs::metadata(path)
        .await
        .map_err(|error| io_failure(&error, path))?;
    if !metadata.is_file() {
        return Err(ToolError::Failed(format!("not a regular file: {path}")));
    }

    let file = File::open(path)
        .await
        .map_err(|error| io_failure(&error, path))?;
    let mut reader = BufReader::new(file);
    let skipped = skip_lines(&mut reader, offset)
        .await
        .map_err(|error| io_failure(&error, path))?;
    let mut bytes = Vec::new();
    reader
        .take(BYTE_LIMIT as u64 + 1)
        .read_to_end(&mut bytes)
        .await
        .map_err(|error| io_failure(&error, path))?;

    Ok(Window { skipped, bytes })
}

/// Returns how many lines were skipped: fewer than `count` at the end of the file.
async fn skip_lines(reader: &mut (impl AsyncBufRead + Unpin), count: usize) -> io::Result<usize> {
    let mut skipped = 0;
    while skipped < count {
        let buffer = reader.fill_buf().await?;
        if buffer.is_empty() {
            break;
        }
        match buffer.iter().position(|&byte| byte == b'\n') {
            Some(end) => {
                reader.consume(end + 1);
                skipped += 1;
            }
            None => {
                let length = buffer.len();
                reader.consume(length);
                // A last line without a newline is a line too.
                if reader.fill_buf().await?.is_empty() {
                    skipped += 1;
                }
            }
        }
    }
    Ok(skipped)
}

fn io_failure(error: &io::Error, path: &str) -> ToolError {
    let message = match error.kind() {
        io::ErrorKind::NotFound => format!("file not found: {path}"),
        io::ErrorKind::PermissionDenied => format!("permission denied: {path}"),
        kind => format!("could not read {path}: {kind}"),
    };
    ToolError::Failed(message)
}
