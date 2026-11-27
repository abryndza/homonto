//! The `glob` tool: files and directories whose path matches a glob pattern, newest first.

use std::{
    fs::Metadata,
    io,
    path::{Component, Path, PathBuf},
    time::SystemTime,
};

use async_trait::async_trait;
use globset::{GlobBuilder, GlobMatcher};
use ignore::{DirEntry, WalkBuilder};
use serde::Deserialize;
use serde_json::json;

use super::{ToolCall, ToolError, ToolOutput, ToolSpec, parse_arguments};

/// The most results returned, and the most entries visited by the walk.
const RESULT_LIMIT: usize = 100;
const WALK_LIMIT: usize = 1000;

pub(super) fn spec() -> ToolSpec {
    ToolSpec {
        name: "glob",
        description: "Finds files and directories whose path matches a glob pattern and \
                      returns them one per line, newest first. A directory ends with `/`. \
                      `*` stays inside one directory, `**` matches at any depth. The pattern \
                      is case-sensitive and matched against the path relative to the searched \
                      directory.",
        parameters: json!({
            "type": "object",
            "properties": {
                "pattern": {
                    "type": "string",
                    "description": "Glob pattern, for example `**/*.rs` or `src/**/mod.rs`.",
                },
                "path": {
                    "type": ["string", "null"],
                    "description": "Directory to search in. A relative path starts at the \
                                    working directory. null searches the working directory.",
                },
            },
            "required": ["pattern", "path"],
            "additionalProperties": false,
        }),
    }
}

pub(super) fn build(arguments: &str) -> Result<Box<dyn ToolCall>, ToolError> {
    Ok(Box::new(Glob {
        arguments: parse_arguments(arguments)?,
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GlobArguments {
    pattern: String,
    #[serde(deserialize_with = "Option::deserialize")]
    path: Option<String>,
}

struct Glob {
    arguments: GlobArguments,
}

#[async_trait]
impl ToolCall for Glob {
    fn is_concurrency_safe(&self) -> bool {
        true
    }

    fn describe(&self) -> String {
        match &self.arguments.path {
            Some(path) => format!("glob {} in {path}", self.arguments.pattern),
            None => format!("glob {}", self.arguments.pattern),
        }
    }

    async fn run(self: Box<Self>) -> Result<ToolOutput, ToolError> {
        let GlobArguments { pattern, path } = self.arguments;
        let matcher = compile(&pattern)?;
        tokio::task::spawn_blocking(move || search(&matcher, path.as_deref()))
            .await
            .map_err(|error| ToolError::Failed(format!("the search failed: {error}")))?
    }
}

fn compile(pattern: &str) -> Result<GlobMatcher, ToolError> {
    GlobBuilder::new(pattern)
        .literal_separator(true)
        .case_insensitive(false)
        .build()
        .map(|glob| glob.compile_matcher())
        .map_err(|error| ToolError::Failed(format!("invalid pattern: {error}")))
}

/// One matching entry.
struct Found {
    modified: SystemTime,
    shown: String,
}

fn search(matcher: &GlobMatcher, path: Option<&str>) -> Result<ToolOutput, ToolError> {
    let working_dir = std::env::current_dir()
        .map_err(|error| ToolError::Failed(format!("no working directory: {error}")))?;
    let root = match path {
        Some(path) => normalize(&working_dir.join(path)),
        None => working_dir.clone(),
    };
    check_directory(&root, path.unwrap_or("."))?;

    let Walked { mut found, stopped } = walk(matcher, &root, &working_dir);
    found.sort_by(|a, b| {
        b.modified
            .cmp(&a.modified)
            .then_with(|| a.shown.cmp(&b.shown))
    });

    Ok(ToolOutput::new(report(found, stopped)))
}

/// Resolves `.` and `..` by the text of the path, without touching the file system, so that
/// the shown paths are the same whatever way the directory was given. A symlink before a `..`
/// is not followed, which is why this is not `canonicalize`.
fn normalize(path: &Path) -> PathBuf {
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                normalized.pop();
            }
            Component::Prefix(_) | Component::RootDir | Component::Normal(_) => {
                normalized.push(component)
            }
        }
    }
    normalized
}

/// The text returned to the model: the found paths, then a notice for each limit that applied.
fn report(found: Vec<Found>, stopped: bool) -> String {
    let mut lines: Vec<String> = Vec::new();
    if found.is_empty() {
        lines.push("No files found".to_string());
    }
    let cut = found.len() > RESULT_LIMIT;
    lines.extend(
        found
            .into_iter()
            .take(RESULT_LIMIT)
            .map(|entry| entry.shown),
    );
    if cut {
        lines.push(format!(
            "[Cut at the limit of {RESULT_LIMIT} files. Use a narrower pattern or path.]"
        ));
    }
    if stopped {
        lines.push(format!(
            "[Stopped after {WALK_LIMIT} entries; the result is incomplete. Use a narrower path.]"
        ));
    }
    lines.join("\n")
}

fn check_directory(root: &Path, given: &str) -> Result<(), ToolError> {
    match std::fs::metadata(root) {
        Ok(metadata) if metadata.is_dir() => Ok(()),
        Ok(_) => Err(ToolError::Failed(format!("not a directory: {given}"))),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            Err(ToolError::Failed(format!("directory not found: {given}")))
        }
        Err(error) => Err(ToolError::Failed(format!(
            "could not open {given}: {error}"
        ))),
    }
}

/// What the walk collected, and whether it hit the walk limit before the end of the tree.
struct Walked {
    found: Vec<Found>,
    stopped: bool,
}

fn walk(matcher: &GlobMatcher, root: &Path, working_dir: &Path) -> Walked {
    let walker = WalkBuilder::new(root)
        .standard_filters(false)
        .git_ignore(true)
        .git_global(true)
        .git_exclude(true)
        .ignore(true)
        .parents(true)
        .follow_links(false)
        .sort_by_file_name(|a, b| a.cmp(b))
        .filter_entry(|entry| entry.file_name() != ".git")
        .build();

    let mut found = Vec::new();
    let mut visited = 0;
    // A search skips an entry it cannot read (permissions, a file deleted during the walk)
    // instead of failing: one bad entry must not hide the other results.
    for entry in walker.filter_map(Result::ok) {
        let Ok(relative) = entry.path().strip_prefix(root) else {
            continue;
        };
        if relative.as_os_str().is_empty() {
            continue;
        }
        visited += 1;
        if visited > WALK_LIMIT {
            return Walked {
                found,
                stopped: true,
            };
        }
        if !matcher.is_match(relative) {
            continue;
        }
        let Some((metadata, modified)) = readable_metadata(&entry) else {
            continue;
        };
        found.push(Found {
            modified,
            shown: display(entry.path(), working_dir, metadata.is_dir()),
        });
    }
    Walked {
        found,
        stopped: false,
    }
}

/// The entry's metadata and modification time, or `None` when the entry cannot be read; the
/// caller skips it (see `walk`).
fn readable_metadata(entry: &DirEntry) -> Option<(Metadata, SystemTime)> {
    let metadata = entry.metadata().ok()?;
    let modified = metadata.modified().ok()?;
    Some((metadata, modified))
}

/// Relative to the working directory, absolute when outside it. A directory ends with `/`.
fn display(path: &Path, working_dir: &Path, is_dir: bool) -> String {
    let mut text = path
        .strip_prefix(working_dir)
        .unwrap_or(path)
        .display()
        .to_string();
    if is_dir {
        text.push('/');
    }
    text
}
