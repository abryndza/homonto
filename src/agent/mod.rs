//! The agent loop: takes commands from the front end, talks to the provider and reports events back.

mod agent_loop;
mod interface;
#[cfg(test)]
mod mock_provider;
#[cfg(test)]
mod mock_tools;
#[cfg(test)]
mod tests;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the agent loop doesn't run tools yet")
)]
mod tools_orchestrator;

pub use agent_loop::AgentLoop;
pub use interface::{AgentEvent, Command};
