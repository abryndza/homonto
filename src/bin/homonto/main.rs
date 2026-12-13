mod agent_loop_channels;
mod app;
mod banner;
mod chat_input;
mod event_loop;
mod history;
mod keymap;
mod reasoning_status;
mod screen;
mod terminal;
#[cfg(test)]
mod test_support;

use std::{fmt::Display, io, process::ExitCode};

use crossterm::event::EventStream;
use homonto::{
    agent::AgentLoop,
    provider::{Provider, ProviderKind, create_provider},
};
use ratatui::Viewport;
use tokio::{io::stdout, sync::mpsc};

use crate::{
    agent_loop_channels::AgentLoopChannels,
    screen::Screen,
    terminal::{BracketedPaste, HiddenCursor, KeyboardEnhancement, MouseCapture},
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
    let agent_loop = spawn_agent_loop(provider);

    // Only for the setup: raw mode, the alternate screen and the panic hook. This terminal
    // writes to stdout directly, so the app draws through `Screen` instead.
    drop(ratatui::init());
    let result = run(agent_loop).await;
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
fn spawn_agent_loop(provider: Box<dyn Provider>) -> AgentLoopChannels {
    let (commands, command_receiver) = mpsc::channel(COMMAND_CAPACITY);
    let (event_sender, events) = mpsc::unbounded_channel();
    tokio::spawn(AgentLoop::new(provider, command_receiver, event_sender).run());
    AgentLoopChannels::new(commands, events)
}

async fn run(agent_loop: AgentLoopChannels) -> io::Result<()> {
    let _keyboard_enhancement = KeyboardEnhancement::enable()?;
    let _bracketed_paste = BracketedPaste::enable()?;
    let _mouse_capture = MouseCapture::enable()?;
    let _hidden_cursor = HiddenCursor::enable()?;

    let screen = Screen::new(stdout(), Viewport::Fullscreen)?;
    event_loop::run(screen, EventStream::new(), agent_loop).await
}

#[expect(
    clippy::print_stderr,
    reason = "the terminal is not in use, so stderr is the only place left to tell the user"
)]
fn report(error: &dyn Display) -> ExitCode {
    eprintln!("error: {error}");
    ExitCode::FAILURE
}
