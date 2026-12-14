use std::io::BufReader;
use std::panic;
use std::path::{Path, PathBuf};

use async_trait::async_trait;
use schemars::JsonSchema;
use serde::Deserialize;
use tokio::fs::{self, File};
use tokio::task;

use crate::tool::page::{PageSize, ReadError, read_lines};
use crate::tool::{ToolError, ToolExecution, ToolOutput, ToolResult};

/// Reads one page of a text file. The model sees the doc comments of the fields.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Read {
    /// Absolute, or relative to the working directory.
    path: PathBuf,
    /// The number of the first line to read, counted from 1. Null reads from the start.
    offset: Option<usize>,
    /// How many lines to read, at most 2000. Null reads as many as fit.
    limit: Option<usize>,
}

impl Read {
    pub(super) const NAME: &str = "read";
    pub(super) const DESCRIPTION: &str = "Reads a text file. Each line comes after its number, \
        as in `12: text`; the number is not a part of the file. One call gives at most 2000 lines \
        or 50 KB of the file. If there is more, a note at the end gives the offset to read on from.";

    async fn read(&self) -> Result<String, ReadError> {
        let file = open_regular_file(&self.path).await?.into_std().await;

        let (first_line, size) = (self.first_line(), self.page_size());
        task::spawn_blocking(move || read_lines(BufReader::new(file), first_line, size))
            .await
            .unwrap_or_else(|error| panic::resume_unwind(error.into_panic()))
    }

    // The model may send 0 for a number it doesn't want to set.

    fn first_line(&self) -> usize {
        self.offset.unwrap_or_default().max(1)
    }

    fn page_size(&self) -> PageSize {
        let lines = match self.limit {
            None | Some(0) => PageSize::MAX.lines,
            Some(limit) => limit.min(PageSize::MAX.lines),
        };
        PageSize {
            lines,
            ..PageSize::MAX
        }
    }
}

async fn open_regular_file(path: &Path) -> Result<File, ReadError> {
    // Opening a pipe can wait forever, and a device may have no end.
    if !fs::metadata(path).await?.is_file() {
        return Err(ReadError::NotAFile);
    }
    Ok(File::open(path).await?)
}

#[async_trait]
impl ToolExecution for Read {
    fn describe(&self) -> String {
        format!("read {}", self.path.display())
    }

    async fn execute(self: Box<Self>) -> ToolResult {
        self.read()
            .await
            .map(ToolOutput)
            .map_err(|error| ToolError::Failed(format!("{}: {error}", self.path.display())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_description_names_the_file() {
        let read = read(None, None);

        assert_eq!(read.describe(), "read src/main.rs");
    }

    #[test]
    fn zero_is_like_no_offset_and_no_limit() {
        let (zero, unset) = (read(Some(0), Some(0)), read(None, None));

        assert_eq!(zero.first_line(), unset.first_line());
        assert_eq!(zero.page_size().lines, unset.page_size().lines);
    }

    #[test]
    fn a_limit_over_the_maximum_gives_the_maximum() {
        assert_eq!(read(None, Some(5000)).page_size().lines, 2000);
    }

    fn read(offset: Option<usize>, limit: Option<usize>) -> Read {
        Read {
            path: PathBuf::from("src/main.rs"),
            offset,
            limit,
        }
    }
}
