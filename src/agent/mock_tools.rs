//! Tools for tests: they do nothing but take time.

use std::time::Duration;

use async_trait::async_trait;
use serde_json::Value;
use tokio::time::sleep;

use crate::tool::{PreparedExecution, ToolError, ToolExecution, ToolOutput, ToolResult};

/// `wait` and `wait_alone` take the milliseconds to wait as their argument. Only `wait` is
/// concurrency-safe. `broken` panics, and any other tool is unknown.
pub(super) fn create(name: &str, arguments: &Value) -> Result<Box<dyn ToolExecution>, ToolError> {
    let milliseconds = || arguments.as_u64().expect("not a number of milliseconds");
    match name {
        "wait" => Ok(Box::new(Wait {
            milliseconds: milliseconds(),
            is_concurrency_safe: true,
        })),
        "wait_alone" => Ok(Box::new(Wait {
            milliseconds: milliseconds(),
            is_concurrency_safe: false,
        })),
        "broken" => Ok(Box::new(Broken)),
        _ => Err(ToolError::UnknownTool(name.to_owned())),
    }
}

struct Wait {
    milliseconds: u64,
    is_concurrency_safe: bool,
}

#[async_trait]
impl ToolExecution for Wait {
    fn describe(&self) -> String {
        format!("wait {}", self.milliseconds)
    }

    fn is_concurrency_safe(&self) -> bool {
        self.is_concurrency_safe
    }

    async fn prepare(self: Box<Self>) -> Result<Box<dyn PreparedExecution>, ToolError> {
        Ok(self)
    }
}

#[async_trait]
impl PreparedExecution for Wait {
    async fn execute(self: Box<Self>) -> ToolResult {
        sleep(Duration::from_millis(self.milliseconds)).await;
        Ok(ToolOutput(format!("waited {}", self.milliseconds)))
    }
}

struct Broken;

#[async_trait]
impl ToolExecution for Broken {
    fn describe(&self) -> String {
        "broken".to_owned()
    }

    fn is_concurrency_safe(&self) -> bool {
        true
    }

    async fn prepare(self: Box<Self>) -> Result<Box<dyn PreparedExecution>, ToolError> {
        Ok(self)
    }
}

#[async_trait]
impl PreparedExecution for Broken {
    async fn execute(self: Box<Self>) -> ToolResult {
        panic!("a bug in the tool")
    }
}
