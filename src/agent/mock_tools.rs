//! Tools for tests: they do nothing but take time.

use std::time::Duration;

use async_trait::async_trait;
use serde_json::Value;
use tokio::time::sleep;

use crate::permission::{Decision, Policy};
use crate::tool::{Output, PreparedExecution, ToolError, ToolExecution};

/// `wait`, `wait_alone`, `ask`, `ask_alone` and `denied` take the milliseconds to wait as their
/// argument. The ones with `_alone` are not concurrency-safe. `failing_prepare` can't be prepared,
/// `broken` panics, and any other tool is unknown. `MockPolicy` decides about them by their names.
pub(super) fn create(name: &str, arguments: &Value) -> Result<Box<dyn ToolExecution>, ToolError> {
    let wait = |name, is_concurrency_safe| {
        Box::new(Wait {
            name,
            milliseconds: arguments.as_u64().expect("not a number of milliseconds"),
            is_concurrency_safe,
        })
    };
    match name {
        "wait" => Ok(wait("wait", true)),
        "wait_alone" => Ok(wait("wait_alone", false)),
        "ask" => Ok(wait("ask", true)),
        "ask_alone" => Ok(wait("ask_alone", false)),
        "denied" => Ok(wait("denied", true)),
        "failing_prepare" => Ok(Box::new(FailingPrepare)),
        "broken" => Ok(Box::new(Broken)),
        _ => Err(ToolError::UnknownTool(name.to_owned())),
    }
}

pub(super) struct MockPolicy;

impl Policy for MockPolicy {
    fn evaluate(&self, call: &dyn PreparedExecution) -> Decision {
        match call.name() {
            "ask" | "ask_alone" => Decision::Ask,
            "denied" => Decision::Deny,
            _ => Decision::Allow,
        }
    }
}

struct Wait {
    name: &'static str,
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
    fn name(&self) -> &'static str {
        self.name
    }

    fn is_read_only(&self) -> bool {
        true
    }

    async fn execute(self: Box<Self>, output: &mut Output) -> Result<(), ToolError> {
        output.push(b"waited");
        sleep(Duration::from_millis(self.milliseconds)).await;
        output.push(format!(" {}", self.milliseconds).as_bytes());
        Ok(())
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
    fn name(&self) -> &'static str {
        "broken"
    }

    fn is_read_only(&self) -> bool {
        true
    }

    async fn execute(self: Box<Self>, _output: &mut Output) -> Result<(), ToolError> {
        panic!("a bug in the tool")
    }
}

struct FailingPrepare;

#[async_trait]
impl ToolExecution for FailingPrepare {
    fn describe(&self) -> String {
        "failing_prepare".to_owned()
    }

    fn is_concurrency_safe(&self) -> bool {
        true
    }

    async fn prepare(self: Box<Self>) -> Result<Box<dyn PreparedExecution>, ToolError> {
        Err(ToolError::Failed("nothing to prepare".to_owned()))
    }
}
