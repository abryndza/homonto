//! The TUI event loop: keys and agent events in, a redraw after each.

use std::{io, sync::Arc, thread};

use crossterm::event::{self, Event as TerminalEvent, KeyEventKind};
use ratatui::DefaultTerminal;
use tokio::sync::mpsc;

use super::{App, view::draw};
use crate::{
    agent::{self, Agent, Config},
    provider::Provider,
};

/// Runs the chat until the user quits. The terminal is restored on every exit,
/// including a panic (`ratatui::init` installs the hook).
pub async fn run(
    provider: Arc<dyn Provider>,
    system_prompt: String,
    config: Config,
) -> io::Result<()> {
    let agent = agent::spawn(provider, system_prompt, config);
    let mut terminal = ratatui::init();

    let result = event_loop(&mut terminal, agent).await;

    ratatui::restore();
    result
}

async fn event_loop(terminal: &mut DefaultTerminal, agent: Agent) -> io::Result<()> {
    // Dropping `commands` when this function returns ends the agent.
    let Agent {
        commands,
        mut events,
        task: _,
    } = agent;
    let mut terminal_events = read_terminal_events();
    let mut app = App::default();

    while !app.should_quit() {
        let mut max_scroll_back = 0;
        terminal.draw(|frame| max_scroll_back = draw(frame, &app))?;
        app.limit_scroll(max_scroll_back);

        tokio::select! {
            Some(terminal_event) = terminal_events.recv() => {
                if let TerminalEvent::Key(key) = terminal_event?
                    && key.kind == KeyEventKind::Press
                    && let Some(command) = app.handle_key(key)
                    && commands.send(command).is_err()
                {
                    break;
                }
            }
            Some(agent_event) = events.recv() => app.apply_event(agent_event),
            else => break,
        }
    }

    Ok(())
}

/// `crossterm` reads the terminal with a blocking call, so it gets its own thread.
/// The thread ends when the receiver is dropped, at the next terminal event.
fn read_terminal_events() -> mpsc::UnboundedReceiver<io::Result<TerminalEvent>> {
    let (sender, receiver) = mpsc::unbounded_channel();

    thread::spawn(move || {
        loop {
            let terminal_event = event::read();
            let failed = terminal_event.is_err();
            if sender.send(terminal_event).is_err() || failed {
                break;
            }
        }
    });

    receiver
}
