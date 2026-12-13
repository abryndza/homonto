use std::io::{self, BufRead};
use std::path::{Path, PathBuf};

use async_trait::async_trait;
use schemars::JsonSchema;
use serde::Deserialize;
use tokio::fs::File;
use tokio::io::AsyncReadExt;

use crate::tool::{ToolError, ToolExecution, ToolOutput, ToolResult};

const MAX_LINES: usize = 2000;
/// A file can have one huge line, which the line limit would let through.
const MAX_BYTES: usize = 256 * 1024;
/// One whole character (at most 4 bytes) over `MAX_BYTES`, to see that the file is longer.
const READ_LIMIT: usize = MAX_BYTES + 4;
const CUT_NOTICE: &str = "\n[cut: the file is longer than 2000 lines or 256 KB]";

/// Reads the beginning of a text file. The model sees the doc comments of the fields.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Read {
    /// Absolute, or relative to the working directory.
    path: PathBuf,
}

impl Read {
    pub(super) const NAME: &str = "read";
    pub(super) const DESCRIPTION: &str = "Reads a text file. A file longer than 2000 lines or \
        256 KB is cut: only its beginning comes back, with a note at the end.";
}

#[async_trait]
impl ToolExecution for Read {
    fn describe(&self) -> String {
        format!("read {}", self.path.display())
    }

    async fn execute(self: Box<Self>) -> ToolResult {
        match read_start(&self.path).await {
            Ok(text) => Ok(ToolOutput(text)),
            Err(error) => Err(ToolError::Failed(format!(
                "{}: {}",
                self.path.display(),
                error.kind()
            ))),
        }
    }
}

/// Reads only as much as the output can hold, so a huge file costs no more than a small one.
async fn read_start(path: &Path) -> io::Result<String> {
    let mut bytes = Vec::new();
    let file = File::open(path).await?;
    file.take(READ_LIMIT as u64).read_to_end(&mut bytes).await?;

    decode(bytes).map(cut)
}

fn read_lines(file: impl BufRead, offset: usize, limit: usize) -> io::Result<String> {
    read_page(file, offset, limit).map(|page| page.to_output())
}

struct Page {
    first_line: usize,
    bytes: Vec<u8>,
    next_line: Option<usize>,
}

fn read_page(mut file: impl BufRead, first_line: usize, limit: usize) -> io::Result<Page> {
    for _ in 1..first_line {
        file.skip_until(b'\n')?;
    }

    let mut page = Page {
        first_line,
        bytes: Vec::new(),
        next_line: None,
    };
    let mut line = first_line;
    while !is_at_end(&mut file)? {
        if line - first_line == limit {
            page.next_line = Some(line);
            break;
        }
        file.read_until(b'\n', &mut page.bytes)?;
        line += 1;
    }
    Ok(page)
}

fn is_at_end(file: &mut impl BufRead) -> io::Result<bool> {
    file.fill_buf().map(<[u8]>::is_empty)
}

impl Page {
    fn to_output(&self) -> String {
        let text = String::from_utf8_lossy(&self.bytes);

        let mut output = String::with_capacity(text.len());
        for (number, line) in (self.first_line..).zip(text.split_inclusive('\n')) {
            output.push_str(&number.to_string());
            output.push_str(": ");
            output.push_str(line);
        }
        if let Some(next) = self.next_line {
            output.push_str(&format!("[cut: to read on, use offset {next}]"));
        }
        output
    }
}

fn decode(mut bytes: Vec<u8>) -> io::Result<String> {
    // The read limit can fall inside a character: `error_len` is `None` only for such an end.
    if bytes.len() == READ_LIMIT
        && let Err(error) = str::from_utf8(&bytes)
        && error.error_len().is_none()
    {
        bytes.truncate(error.valid_up_to());
    }
    String::from_utf8(bytes).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

fn cut(mut text: String) -> String {
    let lines_end: usize = text
        .split_inclusive('\n')
        .take(MAX_LINES)
        .map(str::len)
        .sum();
    let end = lines_end.min(text.floor_char_boundary(MAX_BYTES));

    if end < text.len() {
        text.truncate(end);
        text.push_str(CUT_NOTICE);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_description_names_the_file() {
        let read = Read {
            path: PathBuf::from("src/main.rs"),
        };

        assert_eq!(read.describe(), "read src/main.rs");
    }

    #[test]
    fn every_line_has_its_number() {
        assert_eq!(
            read_lines("fn main() {\n\n}\n".as_bytes(), 1, MAX_LINES).unwrap(),
            "1: fn main() {\n2: \n3: }\n"
        );
    }

    #[test]
    fn a_page_has_the_asked_lines_and_says_where_the_next_one_starts() {
        assert_eq!(
            read_lines("a\nb\nc\nd\n".as_bytes(), 2, 2).unwrap(),
            "2: b\n3: c\n[cut: to read on, use offset 4]"
        );
    }

    #[test]
    fn the_last_page_has_no_note() {
        assert_eq!(
            read_lines("a\nb\nc\nd".as_bytes(), 3, 2).unwrap(),
            "3: c\n4: d"
        );
    }

    #[test]
    fn an_empty_file_gives_an_empty_output() {
        assert_eq!(read_lines("".as_bytes(), 1, MAX_LINES).unwrap(), "");
    }

    #[test]
    fn an_offset_past_the_end_is_an_error_with_the_number_of_lines() {
        let error = read_lines("a\nb\n".as_bytes(), 3, MAX_LINES).unwrap_err();

        assert!(error.to_string().contains("2 lines"), "{error}");
    }

    #[test]
    fn an_offset_far_past_the_end_is_an_error_with_the_number_of_lines() {
        let error = read_lines("a\nb".as_bytes(), usize::MAX, MAX_LINES).unwrap_err();

        assert!(error.to_string().contains("2 lines"), "{error}");
    }

    #[test]
    fn a_binary_file_is_an_error() {
        let error = read_lines(b"\x7fELF\x02\0\0".as_slice(), 1, MAX_LINES).unwrap_err();

        assert!(error.to_string().contains("binary"), "{error}");
    }
}
