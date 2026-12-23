use crate::tool::PreparedExecution;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Allow,
    /// The user decides.
    Ask,
    /// The call doesn't run and the user is not asked.
    Deny,
}

/// `Sync`, since the tools that run at the same time share one policy.
pub trait Policy: Send + Sync {
    fn evaluate(&self, call: &dyn PreparedExecution) -> Decision;
}
