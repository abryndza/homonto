mod app;
mod banner;
mod chat_input;
mod event_loop;
mod history;
mod keymap;
mod reasoning_status;
mod terminal;
#[cfg(test)]
mod test_support;

use std::{fmt::Display, io, process::ExitCode};

use crossterm::event::EventStream;
use homonto::{
    agent::AgentLoop,
    provider::{Provider, ProviderKind, create_provider},
};
use ratatui::DefaultTerminal;
use tokio::sync::mpsc;

use crate::{
    event_loop::Agent,
    terminal::{BracketedPaste, KeyboardEnhancement, MouseCapture},
};

const SYSTEM_PROMPT: &str = "You are homonto, a coding assistant in the user's terminal. \
                             Answer briefly, in plain text.";

/// Commands come from key presses, so a few are plenty before the event loop holds them back.
const COMMAND_CAPACITY: usize = 32;

#[tokio::main]
async fn main() -> ExitCode {
    let provider = match create_provider(
        ProviderKind::Azure,
        &reqwest::Client::new(),
        SYSTEM_PROMPT,
        &[],
    ) {
        Ok(provider) => provider,
        Err(error) => return report(&error),
    };
    let agent = spawn_agent_loop(provider);

    let mut terminal = ratatui::init();
    let result = run(&mut terminal, agent).await;
    ratatui::restore();

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => report(&error),
    }
}

#[expect(
    clippy::disallowed_methods,
    reason = "the agent loop must never wait for the front end; the event loop reads the \
              events in every turn of its loop and draws at most once per frame"
)]
fn spawn_agent_loop(provider: Box<dyn Provider>) -> Agent {
    let (commands, command_receiver) = mpsc::channel(COMMAND_CAPACITY);
    let (event_sender, events) = mpsc::unbounded_channel();
    tokio::spawn(AgentLoop::new(provider, command_receiver, event_sender).run());
    Agent { commands, events }
}

async fn run(terminal: &mut DefaultTerminal, agent: Agent) -> io::Result<()> {
    let _keyboard_enhancement = KeyboardEnhancement::enable()?;
    let _bracketed_paste = BracketedPaste::enable()?;
    let _mouse_capture = MouseCapture::enable()?;
    event_loop::run(terminal, EventStream::new(), agent).await
}

#[expect(
    clippy::print_stderr,
    reason = "the terminal is not in use, so stderr is the only place left to tell the user"
)]
fn report(error: &dyn Display) -> ExitCode {
    eprintln!("error: {error}");
    ExitCode::FAILURE
}
