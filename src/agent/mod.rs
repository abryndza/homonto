//! The agent loop: takes commands from the front end, talks to the provider and reports events back.

mod agent_loop;
mod interface;
#[cfg(test)]
mod mock_provider;

pub use agent_loop::AgentLoop;
pub use interface::{AgentEvent, Command};
