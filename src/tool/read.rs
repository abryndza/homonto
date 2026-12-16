use std::path::PathBuf;

use async_trait::async_trait;
use schemars::JsonSchema;
use serde::Deserialize;

use crate::tool::file::{Lines, into_text, read_lines};
use crate::tool::output::{MAX_BYTES, MAX_LINES};
use crate::tool::{Output, PreparedExecution, ToolError, ToolExecution};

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

    /// Reads only the lines that fit in `Output`, so a huge file costs no more than a small one
    /// and `Output` does not save a copy of a file that the model can read.
    async fn execute(self: Box<Self>, output: &mut Output) -> Result<(), ToolError> {
        let (bytes, next_line) = match read_lines(&self.path, 1..MAX_LINES + 1, MAX_BYTES).await? {
            Lines::ToEnd(bytes) => (bytes, None),
            Lines::Cut { bytes, next_line } => (bytes, Some(next_line)),
        };

        output.push(into_text(&self.path, bytes)?.as_bytes()).await;
        if let Some(line) = next_line {
            output.note(format!("cut: the file goes on at line {line}"));
        }
        Ok(())
    }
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
}
