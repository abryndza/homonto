//! Core library of the harness. The TUI is declared only from the binary.

use std::io;

use cli::Command;
use provider::openai_responses::{OpenAiResponsesConfig, OpenAiResponsesProvider};

pub mod cli;
pub mod conversation;
pub mod provider;
pub mod sse;

/// Entry point called by the binary with the arguments after the program name.
/// Returns the process exit code.
pub fn run(args: impl IntoIterator<Item = String>) -> u8 {
    match cli::parse_args(args) {
        Err(error) => {
            eprintln!("error: {error}");
            2
        }
        Ok(Command::Default) => {
            println!("Hello, world!");
            0
        }
        Ok(Command::Print { prompt }) => run_print(&prompt),
    }
}

fn run_print(prompt: &str) -> u8 {
    let config = match OpenAiResponsesConfig::from_env() {
        Ok(config) => config,
        Err(error) => {
            eprintln!("error: {error}");
            return 1;
        }
    };
    let runtime = match tokio::runtime::Runtime::new() {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("error: cannot start the async runtime: {error}");
            return 1;
        }
    };
    let provider = OpenAiResponsesProvider::new(config);
    runtime.block_on(cli::run_print(
        &provider,
        prompt,
        &mut io::stdout(),
        &mut io::stderr(),
    ))
}
