//! Tools the model can call. The set of built-in tools is closed: `specs` lists them for the
//! model and `build` turns a call from the model into something the agent can run.

mod glob;
mod lines;
mod read;

use std::sync::Arc;

use async_trait::async_trait;
use serde::de::DeserializeOwned;
use serde_json::Value;

/// A tool call from the model whose arguments are already parsed.
#[async_trait]
pub trait ToolCall: Send {
    /// Whether the call can run at the same time as other concurrency-safe calls.
    fn is_concurrency_safe(&self) -> bool;

    /// What the call does, for the user: "read src/main.rs".
    fn describe(&self) -> String;

    async fn run(self: Box<Self>) -> Result<ToolOutput, ToolError>;
}

/// What the model is told about a tool.
pub struct ToolSpec {
    pub name: &'static str,
    pub description: &'static str,
    /// A JSON schema for the strict mode of the API: `additionalProperties` is `false`
    /// and `required` lists every property.
    pub parameters: Value,
}

pub fn specs() -> Vec<ToolSpec> {
    vec![read::spec(), glob::spec()]
}

/// Turns the name and the arguments of a call from the model into a tool call: `build`,
/// or another function in a test.
pub type BuildTool = Arc<dyn Fn(&str, &str) -> Result<Box<dyn ToolCall>, ToolError> + Send + Sync>;

/// Parses `arguments`, the JSON string the model wrote, once.
pub fn build(name: &str, arguments: &str) -> Result<Box<dyn ToolCall>, ToolError> {
    match name {
        "read" => read::build(arguments),
        "glob" => glob::build(arguments),
        _ => Err(ToolError::UnknownTool(name.to_owned())),
    }
}

fn parse_arguments<T: DeserializeOwned>(arguments: &str) -> Result<T, ToolError> {
    serde_json::from_str(arguments).map_err(|error| ToolError::InvalidArguments(error.to_string()))
}

/// The text a tool returns when the call succeeds.
#[derive(Debug, PartialEq, Eq)]
pub struct ToolOutput {
    text: String,
}

impl ToolOutput {
    pub fn new(text: impl Into<String>) -> Self {
        Self { text: text.into() }
    }

    pub fn text(&self) -> &str {
        &self.text
    }
}

/// A failure that is the answer to a tool call. Its text goes to the model and to the user.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ToolError {
    #[error("unknown tool: {0}")]
    UnknownTool(String),

    #[error("invalid arguments: {0}")]
    InvalidArguments(String),

    /// The call was valid but could not be done. Holds a short English sentence.
    #[error("{0}")]
    Failed(String),
}
