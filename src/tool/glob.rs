use std::path::{Path, PathBuf};

use async_trait::async_trait;
use globset::{GlobBuilder, GlobMatcher};
use ignore::{DirEntry, WalkBuilder};
use schemars::JsonSchema;
use serde::Deserialize;
use tokio::sync::oneshot;

use crate::tool::{Output, PreparedExecution, ToolError, ToolExecution};

const MAX_FILES: usize = 100;

/// Finds files by a glob pattern. The model sees the doc comments of the fields.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Glob {
    /// For example `**/*.rs`. It matches paths relative to `path`; `*` stays within one folder.
    pattern: String,
    /// The folder to search, absolute or relative to the working directory. Without it, the
    /// working directory.
    path: Option<PathBuf>,
}

impl Glob {
    pub(super) const NAME: &str = "glob";
    pub(super) const DESCRIPTION: &str = "Finds files whose paths match a glob pattern, one path \
        per line, folder by folder, with the entries of each folder in the order of their names \
        (so `a/x.rs` comes before `a.rs`). Skips hidden files and what `.gitignore` ignores. \
        Gives at most 100 paths, with a note at the end when there are more.";
}

#[async_trait]
impl ToolExecution for Glob {
    fn describe(&self) -> String {
        match &self.path {
            Some(path) => format!("glob {} in {}", self.pattern, path.display()),
            None => format!("glob {}", self.pattern),
        }
    }

    fn is_concurrency_safe(&self) -> bool {
        true
    }

    async fn prepare(self: Box<Self>) -> Result<Box<dyn PreparedExecution>, ToolError> {
        let matcher = GlobBuilder::new(&self.pattern)
            .literal_separator(true)
            .build()
            .map_err(|error| ToolError::InvalidArguments(error.to_string()))?
            .compile_matcher();

        let root = self.path.unwrap_or_else(|| PathBuf::from("."));
        let metadata = tokio::fs::metadata(&root)
            .await
            .map_err(|error| ToolError::file(&root, &error))?;
        if !metadata.is_dir() {
            return Err(ToolError::Failed(format!(
                "{}: not a folder",
                root.display()
            )));
        }

        Ok(Box::new(PreparedGlob { root, matcher }))
    }
}

struct PreparedGlob {
    root: PathBuf,
    matcher: GlobMatcher,
}

#[async_trait]
impl PreparedExecution for PreparedGlob {
    fn name(&self) -> &'static str {
        Glob::NAME
    }

    fn is_read_only(&self) -> bool {
        true
    }

    async fn execute(self: Box<Self>, output: &mut Output) -> Result<(), ToolError> {
        let (sender, receiver) = oneshot::channel();
        tokio::task::spawn_blocking(move || {
            let result = find(&self.root, &self.matcher, || sender.is_closed());
            // Fails only when nobody waits for the result any more.
            drop(sender.send(result));
        });
        // `spawn_blocking` can't be stopped from outside: `find` stops when this future is
        // dropped, since that closes the channel.
        let found = receiver
            .await
            .map_err(|error| ToolError::Failed(format!("the search stopped: {error}")))??;

        output.push(found.paths.as_bytes());
        if found.is_cut {
            output.note(format!(
                "cut: more than {MAX_FILES} files match, give a narrower pattern or path"
            ));
        }
        if found.paths.is_empty() {
            output.note("no file matches".to_owned());
        }
        if found.unreadable > 0 {
            output.note(format!("{} entries could not be read", found.unreadable));
        }
        Ok(())
    }
}

struct Found {
    /// One path per line.
    paths: String,
    is_cut: bool,
    unreadable: usize,
}

/// Walks `root` until `MAX_FILES` files match or `is_stopped` says so.
fn find(
    root: &Path,
    matcher: &GlobMatcher,
    is_stopped: impl Fn() -> bool,
) -> Result<Found, ToolError> {
    let mut found = Found {
        paths: String::new(),
        is_cut: false,
        unreadable: 0,
    };
    let mut count = 0;

    let walk = WalkBuilder::new(root)
        .require_git(false)
        .sort_by_file_name(Ord::cmp)
        .build();
    for entry in walk {
        if is_stopped() {
            break;
        }
        let Ok(entry) = entry else {
            found.unreadable += 1;
            continue;
        };
        if !is_matching_file(&entry, root, matcher)? {
            continue;
        }

        if count == MAX_FILES {
            found.is_cut = true;
            break;
        }
        count += 1;
        found
            .paths
            .push_str(&without_dot_folder(entry.path()).to_string_lossy());
        found.paths.push('\n');
    }
    Ok(found)
}

fn is_matching_file(
    entry: &DirEntry,
    root: &Path,
    matcher: &GlobMatcher,
) -> Result<bool, ToolError> {
    if !entry.file_type().is_some_and(|kind| kind.is_file()) {
        return Ok(false);
    }

    // The walk starts at `root`, so every path it gives has it as a prefix.
    let relative = entry.path().strip_prefix(root).map_err(|error| {
        ToolError::Failed(format!(
            "{}: outside the folder: {error}",
            entry.path().display()
        ))
    })?;
    Ok(matcher.is_match(relative))
}

/// The path without the `./` of the working directory, which says nothing to the model.
fn without_dot_folder(path: &Path) -> &Path {
    path.strip_prefix(".").unwrap_or(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_description_names_the_pattern_and_the_folder() {
        assert_eq!(glob(None).describe(), "glob **/*.rs");
        assert_eq!(
            glob(Some(PathBuf::from("src"))).describe(),
            "glob **/*.rs in src"
        );
    }

    #[test]
    fn globs_can_run_at_the_same_time() {
        assert!(glob(None).is_concurrency_safe());
    }

    fn glob(path: Option<PathBuf>) -> Glob {
        Glob {
            pattern: "**/*.rs".to_owned(),
            path,
        }
    }
}
