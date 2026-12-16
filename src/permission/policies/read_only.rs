use crate::permission::{Decision, Policy};
use crate::tool::PreparedExecution;

/// Allows every call that only reads, whatever it reads, and asks about the rest.
pub struct ReadOnlyPolicy;

impl Policy for ReadOnlyPolicy {
    fn evaluate(&self, call: &dyn PreparedExecution) -> Decision {
        if call.is_read_only() {
            Decision::Allow
        } else {
            Decision::Ask
        }
    }
}

#[cfg(test)]
mod tests {
    use async_trait::async_trait;

    use super::*;
    use crate::tool::{Output, ToolError};

    #[test]
    fn a_call_that_only_reads_is_allowed() {
        let call = Call { is_read_only: true };

        assert_eq!(ReadOnlyPolicy.evaluate(&call), Decision::Allow);
    }

    #[test]
    fn a_call_that_changes_something_asks() {
        let call = Call {
            is_read_only: false,
        };

        assert_eq!(ReadOnlyPolicy.evaluate(&call), Decision::Ask);
    }

    struct Call {
        is_read_only: bool,
    }

    #[async_trait]
    impl PreparedExecution for Call {
        fn name(&self) -> &'static str {
            "call"
        }

        fn is_read_only(&self) -> bool {
            self.is_read_only
        }

        async fn execute(self: Box<Self>, _output: &mut Output) -> Result<(), ToolError> {
            panic!("a policy ran the call")
        }
    }
}
