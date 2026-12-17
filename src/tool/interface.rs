use std::io;
use std::path::Path;
use std::time::Duration;

use async_trait::async_trait;

use crate::tool::Output;

/// One tool call with its arguments already parsed.
#[async_trait]
pub trait ToolExecution: Send {
    /// What the call does, for the user, e.g. `read src/main.rs`. It is never shortened and may
    /// have many lines: only the front end knows how much fits on the screen.
    fn describe(&self) -> String;

    /// The description in the question to the user. Shorter than `describe` when the preview shows
    /// the rest.
    fn describe_in_question(&self) -> String {
        self.describe()
    }

    /// Whether the call can run at the same time as other such calls without them affecting each
    /// other. Reading can; a call that changes something runs alone.
    fn is_concurrency_safe(&self) -> bool;

    /// Loads and checks what the call needs, and changes nothing. `Err` is the answer to the call,
    /// which then doesn't run.
    async fn prepare(self: Box<Self>) -> Result<Box<dyn PreparedExecution>, ToolError>;
}

#[async_trait]
pub trait PreparedExecution: Send {
    /// The name of the tool, for a policy that treats tools differently.
    fn name(&self) -> &'static str;

    /// Whether the call changes nothing, neither in files nor anywhere else.
    fn is_read_only(&self) -> bool;

    /// What the user sees next to the description when asked about the call.
    fn preview(&self) -> Preview {
        Preview::None
    }

    /// How long `execute` may take. Preparing the call and waiting for the user's answer are not
    /// counted.
    fn timeout(&self) -> Duration {
        Duration::from_secs(60)
    }

    /// Writes the text for the model into `output`. Consumes the call, so running it twice doesn't
    /// compile: a second run would repeat what the tool does, e.g. a command.
    ///
    /// The future is dropped when the call runs out of time or is cancelled, so it must not keep
    /// anything running. On `Err` what it wrote is dropped and the model gets only the error.
    async fn execute(self: Box<Self>, output: &mut Output) -> Result<(), ToolError>;
}

/// Says what there is to show. How it looks is up to the front end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Preview {
    /// A text before and after the change: a part of a file or the whole of it.
    Diff {
        before: String,
        after: String,
    },
    Plain(String),
    None,
}

pub type ToolResult = Result<ToolOutput, ToolError>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolOutput(pub String);

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ToolError {
    #[error("unknown tool: {0}")]
    UnknownTool(String),

    #[error("invalid arguments: {0}")]
    InvalidArguments(String),

    #[error("the user refused this call, so it did not run")]
    Refused,

    #[error("the permission policy does not allow this call, so it did not run")]
    Denied,

    /// The message goes to the model, so it says what the model can fix.
    #[error("{0}")]
    Failed(String),

    /// The model still gets what the tool wrote before the time ran out, with a note.
    #[error("{}", .output.0)]
    TimedOut { limit: Duration, output: ToolOutput },
}

impl ToolError {
    /// For a call that ran out of time. `output` is what the tool wrote so far.
    pub(crate) fn timed_out(limit: Duration, mut output: Output) -> Self {
        output.note(timed_out_note(limit));
        Self::TimedOut {
            limit,
            output: output.finish(),
        }
    }

    /// What the user reads. `Display` is for the model, and for a call that ran out of time it
    /// holds the whole output.
    pub fn short_message(&self) -> String {
        if let Self::TimedOut { limit, .. } = self {
            timed_out_note(*limit)
        } else {
            self.to_string()
        }
    }

    pub(super) fn file(path: &Path, error: &io::Error) -> Self {
        Self::Failed(format!("{}: {}", path.display(), error.kind()))
    }
}

fn timed_out_note(limit: Duration) -> String {
    format!("timed out after {} s", limit.as_secs_f64())
}
