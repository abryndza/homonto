use std::fmt::Write as _;
use std::io;
use std::panic::resume_unwind;
use std::path::{Path, PathBuf};

use async_trait::async_trait;
use grep_printer::StandardBuilder;
use grep_regex::RegexMatcher;
use grep_searcher::{BinaryDetection, SearcherBuilder};
use ignore::overrides::{Override, OverrideBuilder};
use ignore::{DirEntry, WalkBuilder};
use schemars::JsonSchema;
use serde::Deserialize;
use tokio::task;

use crate::tool::{Output, PreparedExecution, ToolError, ToolExecution};

const MAX_BYTES: usize = 64 * 1024;
/// A minified file can have one huge line, which would fill the whole limit.
const MAX_LINE_BYTES: u64 = 1000;

/// Searches the contents of files for a regex. The model sees the doc comments of the fields.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Grep {
    /// A regex in the syntax of the Rust `regex` crate.
    pattern: String,
    /// A file or a directory, absolute or relative to the working directory. Without it, the
    /// working directory.
    path: Option<PathBuf>,
    /// Searches only the files whose path matches this glob, e.g. `*.rs`.
    glob: Option<String>,
}

impl Grep {
    pub(super) const NAME: &str = "grep";
    pub(super) const DESCRIPTION: &str = "Searches the contents of files for a regex, skipping \
        binary files and those that git ignores. Gives each matching line as \
        `path:line number:text`, at most 64 KB of them; a note at the end says when there \
        were more.";

    fn search(&self) -> Result<Found, ToolError> {
        let root = self.path.as_deref().unwrap_or(Path::new("."));
        let matcher = RegexMatcher::new(&self.pattern)
            .map_err(|error| ToolError::InvalidArguments(error.to_string()))?;
        let only_glob = self
            .glob
            .as_deref()
            .map(|glob| glob_filter(root, glob))
            .transpose()?;
        let mut searcher = SearcherBuilder::new()
            .line_number(true)
            .binary_detection(BinaryDetection::quit(0))
            .build();
        let mut printer = StandardBuilder::new()
            .max_columns(Some(MAX_LINE_BYTES))
            .max_columns_preview(true)
            .build_no_color(Limited::default());

        for entry in WalkBuilder::new(root).sort_by_file_name(Ord::cmp).build() {
            let entry = entry.map_err(|error| ToolError::Failed(error.to_string()))?;
            if !is_searched(&entry, only_glob.as_ref()) {
                continue;
            }
            let path = entry.path();
            let searched =
                searcher.search_path(&matcher, path, printer.sink_with_path(&matcher, path));
            if printer.get_mut().get_ref().is_full {
                break;
            }
            searched.map_err(|error| ToolError::file(path, &error))?;
        }
        Ok(printer.into_inner().into_inner().into_found())
    }
}

/// Matches the way a line of `.gitignore` does, so `*.rs` matches in subdirectories too. Used as a
/// filter rather than as the walk's override, which would win over `.gitignore` and hidden files.
fn glob_filter(root: &Path, glob: &str) -> Result<Override, ToolError> {
    OverrideBuilder::new(root)
        .add(glob)
        .and_then(|builder| builder.build())
        .map_err(|error| ToolError::InvalidArguments(error.to_string()))
}

/// The path the model gives is searched whatever the glob, as the walk does with ignored files.
fn is_searched(entry: &DirEntry, only_glob: Option<&Override>) -> bool {
    let is_file = entry.file_type().is_some_and(|kind| kind.is_file());
    let matches_glob = entry.depth() == 0
        || only_glob.is_none_or(|glob| glob.matched(entry.path(), false).is_whitelist());
    is_file && matches_glob
}

#[async_trait]
impl ToolExecution for Grep {
    #[expect(
        clippy::let_underscore_must_use,
        reason = "writing to a `String` cannot fail"
    )]
    fn describe(&self) -> String {
        let mut description = format!("grep {}", self.pattern);
        if let Some(path) = &self.path {
            let _ = write!(description, " in {}", path.display());
        }
        if let Some(glob) = &self.glob {
            let _ = write!(description, " ({glob})");
        }
        description
    }

    fn is_concurrency_safe(&self) -> bool {
        true
    }

    async fn prepare(self: Box<Self>) -> Result<Box<dyn PreparedExecution>, ToolError> {
        Ok(self)
    }
}

#[async_trait]
impl PreparedExecution for Grep {
    fn name(&self) -> &'static str {
        Self::NAME
    }

    fn is_read_only(&self) -> bool {
        true
    }

    async fn execute(self: Box<Self>, output: &mut Output) -> Result<(), ToolError> {
        let found = task::spawn_blocking(move || self.search())
            .await
            .unwrap_or_else(|error| resume_unwind(error.into_panic()))?;

        output.push(&found.text);
        if found.is_cut {
            output.note(
                "cut: there are more matches; narrow the pattern, the path or the glob".to_owned(),
            );
        }
        Ok(())
    }
}

/// Whole lines of the results.
struct Found {
    text: Vec<u8>,
    is_cut: bool,
}

/// Takes what the printer writes up to `MAX_BYTES`, then refuses it, which stops the search.
#[derive(Default)]
struct Limited {
    bytes: Vec<u8>,
    is_full: bool,
}

impl Limited {
    fn into_found(mut self) -> Found {
        // The printer writes a line in parts, so a full buffer can end inside one.
        if self.is_full {
            let whole = self
                .bytes
                .iter()
                .rposition(|&byte| byte == b'\n')
                .map_or(0, |end| end + 1);
            self.bytes.truncate(whole);
        }
        Found {
            text: self.bytes,
            is_cut: self.is_full,
        }
    }
}

impl io::Write for Limited {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.bytes.len() + bytes.len() > MAX_BYTES {
            self.is_full = true;
            return Err(io::Error::other("the results are over the limit"));
        }
        self.bytes.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_description_names_the_pattern_and_what_is_searched() {
        assert_eq!(grep(None, None).describe(), "grep fn main");
        assert_eq!(
            grep(Some("src"), Some("*.rs")).describe(),
            "grep fn main in src (*.rs)"
        );
    }

    #[tokio::test]
    async fn searches_run_at_the_same_time_and_change_nothing() {
        let search = Box::new(grep(None, None));
        assert!(search.is_concurrency_safe());

        let prepared = search.prepare().await.unwrap();

        assert_eq!(prepared.name(), "grep");
        assert!(prepared.is_read_only());
    }

    fn grep(path: Option<&str>, glob: Option<&str>) -> Grep {
        Grep {
            pattern: "fn main".to_owned(),
            path: path.map(PathBuf::from),
            glob: glob.map(str::to_owned),
        }
    }
}
