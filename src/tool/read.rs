use std::io;
use std::path::{Path, PathBuf};

use async_trait::async_trait;
use schemars::JsonSchema;
use serde::Deserialize;
use tokio::fs::File;
use tokio::io::AsyncReadExt;

use crate::tool::output::{MAX_BYTES, MAX_LINES};
use crate::tool::{Output, PreparedExecution, ToolError, ToolExecution};

/// One whole character (at most 4 bytes) over `MAX_BYTES`, to see that the file is longer.
const READ_LIMIT: usize = MAX_BYTES + 4;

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
        50 KB is cut: only its beginning comes back, with a note at the end.";
}

#[async_trait]
impl ToolExecution for Read {
    fn describe(&self) -> String {
        format!("read {}", self.path.display())
    }

    fn is_concurrency_safe(&self) -> bool {
        true
    }

    async fn prepare(self: Box<Self>) -> Result<Box<dyn PreparedExecution>, ToolError> {
        Ok(self)
    }
}

#[async_trait]
impl PreparedExecution for Read {
    fn name(&self) -> &'static str {
        Self::NAME
    }

    fn is_read_only(&self) -> bool {
        true
    }

    /// Cuts the text itself, within the limits of `Output`: it must not read a huge file to the
    /// end, nor make `Output` save a copy of a file that the model can read.
    async fn execute(self: Box<Self>, output: &mut Output) -> Result<(), ToolError> {
        let (text, is_cut) = read_start(&self.path)
            .await
            .map_err(|error| ToolError::file(&self.path, &error))?;

        output.push(text.as_bytes()).await;
        if is_cut {
            output.note(format!(
                "cut: the file is longer than {MAX_LINES} lines or {} KB",
                MAX_BYTES / 1024
            ));
        }
        Ok(())
    }
}

/// Reads only as much as the output can hold, so a huge file costs no more than a small one.
async fn read_start(path: &Path) -> io::Result<(String, bool)> {
    let mut bytes = Vec::new();
    let file = File::open(path).await?;
    file.take(READ_LIMIT as u64).read_to_end(&mut bytes).await?;

    decode(bytes).map(cut)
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

/// Also says whether it cut something.
fn cut(mut text: String) -> (String, bool) {
    let lines_end: usize = text
        .split_inclusive('\n')
        .take(MAX_LINES)
        .map(str::len)
        .sum();
    let end = lines_end.min(text.floor_char_boundary(MAX_BYTES));

    let is_cut = end < text.len();
    text.truncate(end);
    (text, is_cut)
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
    fn the_description_names_the_limits_of_the_output() {
        assert!(Read::DESCRIPTION.contains(&format!("{MAX_LINES} lines")));
        assert!(Read::DESCRIPTION.contains(&format!("{} KB", MAX_BYTES / 1024)));
    }

    #[test]
    fn files_can_be_read_at_the_same_time() {
        let read = Read {
            path: PathBuf::from("src/main.rs"),
        };

        assert!(read.is_concurrency_safe());
    }

    #[test]
    fn a_file_at_the_line_limit_is_whole() {
        let text = "line\n".repeat(MAX_LINES);

        assert_eq!(cut(text.clone()), (text, false));
    }

    #[test]
    fn a_file_over_the_line_limit_is_cut_after_the_last_allowed_line() {
        let text = "line\n".repeat(MAX_LINES + 1);

        assert_eq!(cut(text), ("line\n".repeat(MAX_LINES), true));
    }

    #[test]
    fn a_huge_line_is_cut_between_characters() {
        // `ą` takes two bytes, so after the `a` the byte limit falls inside one.
        let text = format!("a{}", "ą".repeat(MAX_BYTES));

        let expected = format!("a{}", "ą".repeat(MAX_BYTES / 2 - 1));
        assert_eq!(cut(text), (expected, true));
    }

    #[test]
    fn a_character_split_by_the_read_limit_is_left_out() {
        // `ą` takes two bytes, so after the `a` the last one has only its first byte.
        let mut bytes = format!("a{}", "ą".repeat(READ_LIMIT / 2)).into_bytes();
        bytes.truncate(READ_LIMIT);

        let expected = format!("a{}", "ą".repeat(READ_LIMIT / 2 - 1));
        assert_eq!(decode(bytes).unwrap(), expected);
    }

    #[test]
    fn a_file_that_ends_inside_a_character_is_an_error() {
        let bytes = vec![b'a', 0xc4]; // the first of the two bytes of `ą`

        assert_eq!(
            decode(bytes).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
    }

    #[test]
    fn a_binary_file_at_the_read_limit_is_an_error() {
        let bytes = vec![0xff; READ_LIMIT];

        assert_eq!(
            decode(bytes).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
    }
}
