//! What the model is told about the machine it works on.

use std::path::Path;

/// The `<environment_context>` block: the working directory and the operating system.
pub fn context(cwd: &Path, os: &str) -> String {
    format!(
        "<environment_context>\n  <cwd>{}</cwd>\n  <os>{}</os>\n</environment_context>",
        escape(&cwd.to_string_lossy()),
        escape(os),
    )
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
