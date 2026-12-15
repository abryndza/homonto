//! Decides whether a tool call may run. It knows nothing about the front end: who asks the user,
//! and how, is up to the agent loop.

mod interface;
mod policies;

pub use interface::{Decision, Policy};
pub use policies::ReadOnlyPolicy;
