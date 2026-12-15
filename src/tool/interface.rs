use async_trait::async_trait;

/// One tool call with its arguments already parsed. It runs in two stages: `prepare`, then
/// `PreparedExecution::execute`.
#[async_trait]
pub trait ToolExecution: Send {
    /// What the call does, for the user, e.g. `read src/main.rs`. It is never shortened and may
    /// have many lines: only the front end knows how much fits on the screen.
    fn describe(&self) -> String;

    /// Whether the call can run at the same time as other such calls without them affecting each
    /// other. Reading can; a call that changes something runs alone.
    fn is_concurrency_safe(&self) -> bool;

    /// Loads and checks what the call needs, and changes nothing. `Err` is the answer to the call,
    /// which then doesn't run. Takes a `Box`, since a `dyn` value can't be moved without one.
    async fn prepare(self: Box<Self>) -> Result<Box<dyn PreparedExecution>, ToolError>;
}

/// A tool call with everything it needs already loaded and checked.
#[async_trait]
pub trait PreparedExecution: Send {
    /// Consumes the call, so running it twice doesn't compile: a second run would repeat what the
    /// tool does, e.g. a command.
    async fn execute(self: Box<Self>) -> ToolResult;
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

    /// The message goes to the model, so it says what the model can fix.
    #[error("{0}")]
    Failed(String),
}
