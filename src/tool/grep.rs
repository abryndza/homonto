use std::fmt::Write as _;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use async_trait::async_trait;
use grep_printer::{Standard, StandardBuilder};
use grep_regex::RegexMatcher;
use grep_searcher::{BinaryDetection, Searcher, SearcherBuilder};
use ignore::overrides::{Override, OverrideBuilder};
use ignore::{DirEntry, WalkBuilder};
use schemars::JsonSchema;
use serde::Deserialize;
use termcolor::NoColor;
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
    pub(super) const DESCRIPTION: &str = "Searches the contents of files for a regex. Skips \
        binary files, hidden ones (whose name starts with a dot, e.g. `.github/`) and those that \
        git or an `.ignore` file ignores. Gives each matching line as `path:line number:text`, \
        at most 64 KB of them; a note at the end says when there were more.";

    fn search(&self, stop: &AtomicBool) -> Result<Found, ToolError> {
        let root = self.path.as_deref().unwrap_or_else(|| Path::new("."));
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
        let mut unreadable = Unreadable::default();

        for entry in WalkBuilder::new(root).sort_by_file_name(Ord::cmp).build() {
            if stop.load(Ordering::Relaxed) {
                break;
            }
            let entry = match entry {
                // The path the model gave can't be read, so there is nothing to search.
                Err(error) if error.depth() == Some(0) => {
                    return Err(ToolError::Failed(error.to_string()));
                }
                Err(error) => {
                    unreadable.add(error.to_string());
                    continue;
                }
                Ok(entry) => entry,
            };
            if !is_searched(&entry, only_glob.as_ref()) {
                continue;
            }
            let path = entry.path();
            let searched = search_file(&mut searcher, &matcher, &mut printer, path);
            if printer.get_mut().get_ref().is_full {
                break;
            }
            match searched {
                Err(error) if entry.depth() == 0 => return Err(ToolError::file(path, &error)),
                Err(error) => unreadable.add(format!("{}: {error}", path.display())),
                Ok(()) => {}
            }
        }
        Ok(printer.into_inner().into_inner().into_found(unreadable))
    }
}

/// Drops all that a binary file printed. It can match before its first NUL byte, and then the
/// printer adds a warning, which isn't a matching line.
fn search_file(
    searcher: &mut Searcher,
    matcher: &RegexMatcher,
    printer: &mut Standard<NoColor<Limited>>,
    path: &Path,
) -> io::Result<()> {
    let start = printer.get_mut().get_ref().bytes.len();
    let mut sink = printer.sink_with_path(matcher, path);
    let searched = searcher.search_path(matcher, path, &mut sink);
    if sink.binary_byte_offset().is_none() {
        return searched;
    }
    // An error here can only be the limit, which dropping the file's lines makes room under.
    printer.get_mut().get_mut().truncate(start);
    Ok(())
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
        let stop = StopOnDrop::default();
        let stopped = Arc::clone(&stop.0);
        let found = task::spawn_blocking(move || self.search(&stopped))
            .await
            .map_err(|error| ToolError::Failed(error.to_string()))??;

        output.push(&found.text);
        if found.text.is_empty() {
            output.note("no matches".to_owned());
        }
        if found.is_cut {
            output.note(
                "cut: there are more matches; narrow the pattern, the path or the glob".to_owned(),
            );
        }
        if let Some(note) = found.unreadable.note() {
            output.note(note);
        }
        Ok(())
    }
}

/// A blocking task can't be cancelled, so the search checks this between files.
#[derive(Default)]
struct StopOnDrop(Arc<AtomicBool>);

impl Drop for StopOnDrop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

/// Whole lines of the results.
struct Found {
    text: Vec<u8>,
    is_cut: bool,
    unreadable: Unreadable,
}

/// The paths the search went past because they could not be read.
#[derive(Default)]
struct Unreadable {
    count: usize,
    first: Option<String>,
}

impl Unreadable {
    fn add(&mut self, why: String) {
        self.count += 1;
        self.first.get_or_insert(why);
    }

    fn note(&self) -> Option<String> {
        let first = self.first.as_ref()?;
        let more = match self.count {
            1 => String::new(),
            count => format!(" and {} more", count - 1),
        };
        Some(format!("skipped what could not be read: {first}{more}"))
    }
}

/// Takes what the printer writes up to `MAX_BYTES`, then refuses it, which stops the search.
#[derive(Default)]
struct Limited {
    bytes: Vec<u8>,
    is_full: bool,
}

impl Limited {
    /// Drops what was written from `len` bytes on, which makes room again.
    fn truncate(&mut self, len: usize) {
        self.bytes.truncate(len);
        self.is_full = false;
    }

    fn into_found(mut self, unreadable: Unreadable) -> Found {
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
            unreadable,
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

    #[test]
    fn searches_can_run_at_the_same_time() {
        assert!(grep(None, None).is_concurrency_safe());
    }

    #[tokio::test]
    async fn a_search_changes_nothing() {
        let prepared = Box::new(grep(None, None)).prepare().await.unwrap();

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
