use std::path::{Path, PathBuf};

use async_trait::async_trait;
use schemars::JsonSchema;
use serde::Deserialize;
use tokio::fs;

use crate::tool::file::{Lines, into_text, read_lines};
use crate::tool::{Output, PreparedExecution, Preview, ToolError, ToolExecution};

const MAX_FILE_BYTES: usize = 10 * 1024 * 1024;

/// Replaces one fragment of a file. The model sees the doc comments of the fields.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Edit {
    /// Absolute, or relative to the working directory.
    path: PathBuf,
    /// The text to replace, exactly as it is in the file, with its whitespace and line breaks.
    old_text: String,
    /// The text to put in its place.
    new_text: String,
}

impl Edit {
    pub(super) const NAME: &str = "edit";
    pub(super) const DESCRIPTION: &str = "Replaces one fragment of an existing text file. \
        `old_text` must be in the file exactly once: when it is there more often, add the lines \
        around it. The user sees the change first and may refuse it.";

    fn replace_in(&self, text: &str) -> Result<String, ToolError> {
        if self.old_text.is_empty() {
            return Err(self.error("`old_text` is empty, give the text to replace"));
        }

        // Searching from both ends also finds two places that overlap.
        let first = text.find(&self.old_text);
        let last = text.rfind(&self.old_text);

        if first.is_none() {
            return Err(self.error("`old_text` is not in the file"));
        }
        if first != last {
            return Err(
                self.error("`old_text` is in the file more than once, give a longer fragment")
            );
        }
        Ok(text.replacen(&self.old_text, &self.new_text, 1))
    }

    /// The whole file, as the text that is written back.
    async fn read(&self) -> Result<String, ToolError> {
        match read_lines(&self.path, 1..usize::MAX, MAX_FILE_BYTES).await? {
            Lines::ToEnd(bytes) => into_text(&self.path, bytes),
            Lines::Cut { .. } => Err(self.error(&format!(
                "the file is too long to edit, the limit is {} MB",
                MAX_FILE_BYTES / (1024 * 1024)
            ))),
        }
    }

    fn error(&self, message: &str) -> ToolError {
        ToolError::Failed(format!("{}: {message}", self.path.display()))
    }
}

#[async_trait]
impl ToolExecution for Edit {
    fn describe(&self) -> String {
        format!("edit {}", self.path.display())
    }

    fn is_concurrency_safe(&self) -> bool {
        false
    }

    async fn prepare(self: Box<Self>) -> Result<Box<dyn PreparedExecution>, ToolError> {
        let before = self.read().await?;
        let after = self.replace_in(&before)?;

        Ok(Box::new(PreparedEdit {
            edit: *self,
            before,
            after,
        }))
    }
}

struct PreparedEdit {
    edit: Edit,
    /// The whole file when the user was asked.
    before: String,
    /// The whole file with the fragment replaced.
    after: String,
}

#[async_trait]
impl PreparedExecution for PreparedEdit {
    fn name(&self) -> &'static str {
        Edit::NAME
    }

    fn is_read_only(&self) -> bool {
        false
    }

    /// Only the fragment: with the whole file, the user would look for a small fix in two copies.
    fn preview(&self) -> Preview {
        Preview::Diff {
            before: self.edit.old_text.clone(),
            after: self.edit.new_text.clone(),
        }
    }

    async fn execute(self: Box<Self>, output: &mut Output) -> Result<(), ToolError> {
        let path = &self.edit.path;
        // The question may have waited for long, and somebody may have saved the file since.
        if self.edit.read().await? != self.before {
            return Err(self
                .edit
                .error("the file changed in the meantime and was not edited, read it again"));
        }

        fs::write(path, self.after)
            .await
            .map_err(|error| ToolError::file(path, &error))?;
        output
            .push(format!("edited {}", path.display()).as_bytes())
            .await;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_description_names_the_file() {
        assert_eq!(edit().describe(), "edit src/main.rs");
    }

    #[test]
    fn an_edit_runs_alone() {
        assert!(!edit().is_concurrency_safe());
    }

    #[test]
    fn an_empty_text_to_replace_is_an_error_also_in_an_empty_file() {
        let edit = Edit {
            old_text: String::new(),
            ..edit()
        };

        for file in ["", "one"] {
            let Err(ToolError::Failed(message)) = edit.replace_in(file) else {
                panic!("an empty text was replaced in {file:?}");
            };
            assert!(message.contains("empty"), "{message}");
        }
    }

    fn edit() -> Edit {
        Edit {
            path: PathBuf::from("src/main.rs"),
            old_text: "one".to_owned(),
            new_text: "two".to_owned(),
        }
    }
}
