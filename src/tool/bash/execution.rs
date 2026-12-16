use std::num::NonZeroU64;
use std::time::Duration;

use async_trait::async_trait;
use schemars::JsonSchema;
use serde::Deserialize;

use crate::tool::bash::{analysis, process};
use crate::tool::{Output, PreparedExecution, Preview, ToolError, ToolExecution};

const DEFAULT_SECONDS: u64 = 120;
const MAX_SECONDS: u64 = 600;

/// Runs a command. The model sees the doc comments of the fields.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(in crate::tool) struct Bash {
    command: String,
    /// How long the command may run: 120 by default, at most 600.
    timeout_seconds: Option<NonZeroU64>,
}

impl Bash {
    pub(in crate::tool) const NAME: &str = "bash";
    pub(in crate::tool) const DESCRIPTION: &str = "Runs a command with `bash -c` in the working \
        directory. Each call is a new shell, so `cd` and variables don't last, and what still runs \
        in the background when the shell ends is killed. The command can't ask the user anything. \
        Of an output longer than 2000 lines or 50 KB only the beginning comes back, with the path \
        of a file that has all of it.";
}

#[async_trait]
impl ToolExecution for Bash {
    fn describe(&self) -> String {
        format!("bash {}", self.command)
    }

    fn describe_in_question(&self) -> String {
        "run bash".to_owned()
    }

    fn is_concurrency_safe(&self) -> bool {
        false
    }

    async fn prepare(self: Box<Self>) -> Result<Box<dyn PreparedExecution>, ToolError> {
        Ok(self)
    }
}

#[async_trait]
impl PreparedExecution for Bash {
    fn name(&self) -> &'static str {
        Self::NAME
    }

    fn is_read_only(&self) -> bool {
        analysis::is_read_only(&self.command)
    }

    fn preview(&self) -> Preview {
        Preview::Plain(self.command.clone())
    }

    fn timeout(&self) -> Duration {
        let seconds = self
            .timeout_seconds
            .map_or(DEFAULT_SECONDS, NonZeroU64::get);
        Duration::from_secs(seconds.min(MAX_SECONDS))
    }

    /// A command that fails is not a tool error: its output says what went wrong.
    async fn execute(self: Box<Self>, output: &mut Output) -> Result<(), ToolError> {
        let status = process::run(&self.command, output)
            .await
            .map_err(|error| ToolError::Failed(format!("bash: {error}")))?;

        if !status.success() {
            output.note(status.to_string());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_question_shows_the_command_once_in_the_preview() {
        let bash = bash(None);

        assert_eq!(bash.describe(), "bash cargo test | tail");
        assert_eq!(bash.describe_in_question(), "run bash");
        assert_eq!(bash.preview(), Preview::Plain(bash.command));
    }

    #[test]
    fn a_command_runs_alone() {
        assert!(!bash(None).is_concurrency_safe());
    }

    #[test]
    fn only_a_command_that_changes_nothing_is_read_only() {
        let reading = Bash {
            command: "ls".to_owned(),
            ..bash(None)
        };

        assert!(reading.is_read_only());
        assert!(!bash(None).is_read_only());
    }

    #[test]
    fn the_policy_sees_the_name_of_the_tool() {
        assert_eq!(bash(None).name(), "bash");
    }

    #[test]
    fn the_model_picks_the_time_limit_up_to_ten_minutes() {
        for (asked, seconds) in [(None, 120), (Some(5), 5), (Some(3600), 600)] {
            assert_eq!(bash(asked).timeout(), Duration::from_secs(seconds));
        }
    }

    fn bash(timeout_seconds: Option<u64>) -> Bash {
        Bash {
            command: "cargo test | tail".to_owned(),
            timeout_seconds: timeout_seconds.and_then(NonZeroU64::new),
        }
    }
}
