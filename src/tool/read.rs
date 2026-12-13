use std::path::PathBuf;

use async_trait::async_trait;
use tokio::fs;

use crate::tool::{ToolError, ToolExecution, ToolOutput, ToolResult};

const MAX_LINES: usize = 2000;
/// A file can have one huge line, which the line limit would let through.
const MAX_BYTES: usize = 256 * 1024;
const CUT_NOTICE: &str = "\n[cut: the file is longer than 2000 lines or 256 KB]";

/// Reads the beginning of a text file.
pub struct Read {
    pub path: PathBuf,
}

#[async_trait]
impl ToolExecution for Read {
    fn describe(&self) -> String {
        format!("read {}", self.path.display())
    }

    async fn execute(self: Box<Self>) -> ToolResult {
        match fs::read_to_string(&self.path).await {
            Ok(text) => Ok(ToolOutput(cut(text))),
            Err(error) => Err(ToolError::Failed(format!(
                "{}: {}",
                self.path.display(),
                error.kind()
            ))),
        }
    }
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
    fn a_file_at_the_line_limit_is_whole() {
        let text = "line\n".repeat(MAX_LINES);

        assert_eq!(cut(text.clone()), text);
    }

    #[test]
    fn a_file_over_the_line_limit_is_cut_after_the_last_allowed_line() {
        let text = "line\n".repeat(MAX_LINES + 1);

        assert_eq!(cut(text), "line\n".repeat(MAX_LINES) + CUT_NOTICE);
    }

    #[test]
    fn a_huge_line_is_cut_between_characters() {
        // `ą` takes two bytes, so after the `a` the byte limit falls inside one.
        let text = format!("a{}", "ą".repeat(MAX_BYTES));

        let expected = format!("a{}{CUT_NOTICE}", "ą".repeat(MAX_BYTES / 2 - 1));
        assert_eq!(cut(text), expected);
    }
}
