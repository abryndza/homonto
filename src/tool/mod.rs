//! The tools the model can call.

mod interface;
mod read;

pub use interface::{ToolError, ToolExecution, ToolOutput, ToolResult};
pub use read::Read;
