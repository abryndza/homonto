use std::num::NonZeroUsize;
use std::path::PathBuf;

use async_trait::async_trait;
use schemars::JsonSchema;
use serde::Deserialize;

use crate::tool::file::{Lines, read_lines};
use crate::tool::{Output, PreparedExecution, ToolError, ToolExecution};

const MAX_LINES: usize = 2000;
/// A file can have one huge line, which the line limit would let through.
const MAX_BYTES: usize = 256 * 1024;

/// Reads a part of a text file. The model sees the doc comments of the fields.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Read {
    /// Absolute, or relative to the working directory.
    path: PathBuf,
    /// The line to start at, counted from 1. Without it, the read starts at the beginning.
    offset: Option<NonZeroUsize>,
}

impl Read {
    pub(super) const NAME: &str = "read";
    pub(super) const DESCRIPTION: &str = "Reads a text file, at most 2000 lines or 256 KB \
        of the file at a time. Each line starts with its number and a tab: they are not part of \
        the file and do not count toward the limits. A note at the end says at which line the file goes on: give it as `offset` to read \
        further.";
}

#[async_trait]
impl ToolExecution for Read {
    fn describe(&self) -> String {
        let path = self.path.display();
        match self.offset {
            Some(line) => format!("read {path} from line {line}"),
            None => format!("read {path}"),
        }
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

    async fn execute(self: Box<Self>, output: &mut Output) -> Result<(), ToolError> {
        let start = self.offset.map_or(1, NonZeroUsize::get);
        let lines = start..start.saturating_add(MAX_LINES);

        let (text, next_line) = match read_lines(&self.path, lines, MAX_BYTES).await? {
            Lines::ToEnd(text) if text.is_empty() && start > 1 => {
                let path = self.path.display();
                return Err(ToolError::Failed(format!(
                    "{path}: there is no line {start}"
                )));
            }
            Lines::ToEnd(text) => (text, None),
            Lines::Cut { text, next_line } => (text, Some(next_line)),
        };
        output.push(number_lines(&text, start).as_bytes());
        if let Some(next_line) = next_line {
            output.note(if next_line > start {
                format!("cut: the file goes on at line {next_line}")
            } else {
                format!("cut: line {start} is too long to read whole")
            });
        }
        Ok(())
    }
}

/// Puts each line after its number and a tab, counting from `first_line`.
fn number_lines(text: &str, first_line: usize) -> String {
    (first_line..).zip(text.split_inclusive('\n')).fold(
        String::new(),
        |mut numbered, (number, line)| {
            numbered.push_str(&number.to_string());
            numbered.push('\t');
            numbered.push_str(line);
            numbered
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_description_names_the_file_and_where_the_read_starts() {
        assert_eq!(read(None).describe(), "read src/main.rs");
        assert_eq!(
            read(NonZeroUsize::new(7)).describe(),
            "read src/main.rs from line 7"
        );
    }

    #[test]
    fn lines_are_numbered_from_the_first_line_given() {
        assert_eq!(number_lines("a\nb\n", 1), "1\ta\n2\tb\n");
        assert_eq!(number_lines("a\nb\n", 9), "9\ta\n10\tb\n");
    }

    #[test]
    fn a_last_line_without_a_newline_is_numbered_and_stays_without_one() {
        assert_eq!(number_lines("a\nb", 1), "1\ta\n2\tb");
        assert_eq!(number_lines("", 1), "");
    }

    #[test]
    fn files_can_be_read_at_the_same_time() {
        assert!(read(None).is_concurrency_safe());
    }

    fn read(offset: Option<NonZeroUsize>) -> Read {
        Read {
            path: PathBuf::from("src/main.rs"),
            offset,
        }
    }
}
