//! Command line of the binary: argument parsing and the `--print` debug mode.

use std::io::Write;

use thiserror::Error;

use crate::conversation::{Conversation, ResponseItem};
use crate::provider::{ModelEvent, Provider, ProviderError};

/// What the binary was asked to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// No special flags: the normal mode (the TUI comes later).
    Default,
    /// `--print "<prompt>"`: one request, answer streamed to stdout.
    Print { prompt: String },
}

/// The arguments cannot be understood.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum UsageError {
    #[error("--print needs a prompt: harness --print \"<prompt>\"")]
    MissingPrompt,
}

/// Parses the arguments after the program name.
pub fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Command, UsageError> {
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        if arg == "--print" {
            let prompt = args.next().ok_or(UsageError::MissingPrompt)?;
            return Ok(Command::Print { prompt });
        }
    }
    Ok(Command::Default)
}

/// Sends `prompt` as a one-message conversation. Text goes to `out` as it arrives
/// (flushed per chunk), the token usage goes to `err` as one line at the end. A
/// `ProviderError` is written to `err`. Returns the exit code: 0 on success, 1 on error.
pub async fn run_print(
    provider: &dyn Provider,
    prompt: &str,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    let conversation = Conversation {
        system_prompt: String::new(),
        items: vec![ResponseItem::User {
            text: prompt.to_string(),
        }],
    };
    let mut stream = match provider.stream(&conversation).await {
        Ok(stream) => stream,
        Err(error) => return report(err, &error.to_string()),
    };
    while let Some(event) = stream.recv().await {
        match event {
            Ok(ModelEvent::TextChunk(text)) => {
                if write!(out, "{text}").and_then(|()| out.flush()).is_err() {
                    // stdout is gone (e.g. closed pipe); dropping the stream cancels.
                    return 1;
                }
            }
            Ok(ModelEvent::ItemCompleted(_)) => {}
            Ok(ModelEvent::Done { usage }) => {
                let line = format!(
                    "usage: input_tokens={} output_tokens={} reasoning_tokens={}",
                    usage.input_tokens, usage.output_tokens, usage.reasoning_tokens
                );
                let _ = writeln!(err, "{line}");
                let _ = err.flush();
                return 0;
            }
            Err(error) => return report(err, &error.to_string()),
        }
    }
    report(err, &ProviderError::StreamClosed.to_string())
}

fn report(err: &mut dyn Write, message: &str) -> u8 {
    let _ = writeln!(err, "error: {message}");
    let _ = err.flush();
    1
}
