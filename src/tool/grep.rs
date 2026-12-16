use std::panic::resume_unwind;
use std::path::PathBuf;

use async_trait::async_trait;
use grep_printer::StandardBuilder;
use grep_regex::RegexMatcher;
use grep_searcher::{BinaryDetection, SearcherBuilder};
use ignore::overrides::OverrideBuilder;
use ignore::{Walk, WalkBuilder};
use schemars::JsonSchema;
use serde::Deserialize;
use tokio::task;

use crate::tool::{Output, PreparedExecution, ToolError, ToolExecution};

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
    pub(super) const DESCRIPTION: &str = "Searches the contents of files for a regex. Gives each \
        matching line as `path:line number:text`.";

    fn search(&self) -> Result<Vec<u8>, ToolError> {
        let matcher = RegexMatcher::new(&self.pattern)
            .map_err(|error| ToolError::InvalidArguments(error.to_string()))?;
        let mut searcher = SearcherBuilder::new()
            .line_number(true)
            .binary_detection(BinaryDetection::quit(0))
            .build();
        let mut printer = StandardBuilder::new().build_no_color(Vec::new());

        for entry in self.files()? {
            let entry = entry.map_err(|error| ToolError::Failed(error.to_string()))?;
            if !entry.file_type().is_some_and(|kind| kind.is_file()) {
                continue;
            }
            let path = entry.path();
            searcher
                .search_path(&matcher, path, printer.sink_with_path(&matcher, path))
                .map_err(|error| ToolError::file(path, &error))?;
        }
        Ok(printer.into_inner().into_inner())
    }

    fn files(&self) -> Result<Walk, ToolError> {
        let root = self.path.clone().unwrap_or_else(|| PathBuf::from("."));
        let mut walk = WalkBuilder::new(&root);
        walk.sort_by_file_name(Ord::cmp);
        if let Some(glob) = &self.glob {
            let invalid = |error: ignore::Error| ToolError::InvalidArguments(error.to_string());
            let only_glob = OverrideBuilder::new(&root)
                .add(glob)
                .and_then(|builder| builder.build())
                .map_err(invalid)?;
            walk.overrides(only_glob);
        }
        Ok(walk.build())
    }
}

#[async_trait]
impl ToolExecution for Grep {
    fn describe(&self) -> String {
        format!("grep {}", self.pattern)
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
        output.push(&found);
        Ok(())
    }
}
