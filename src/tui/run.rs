//! The TUI event loop: keys, agent events and the end of a turn in, a redraw after each.

use std::{future::Future, io, panic, pin::Pin, sync::Arc, thread};

use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event as TerminalEvent, KeyEventKind},
    execute,
};
use ratatui::DefaultTerminal;
use tokio::sync::mpsc;

use super::{App, NewTurn, view::draw};
use crate::{agent::Agent, config::Config};

/// Runs the chat until the user quits. The terminal is restored on every exit,
/// including a panic (`ratatui::init` installs the hook).
pub async fn run(config: Arc<Config>) -> io::Result<()> {
    let mut terminal = ratatui::init();
    install_mouse_capture_panic_hook();
    execute!(io::stdout(), EnableMouseCapture)?;

    let result = event_loop(&mut terminal, config).await;

    let _ = execute!(io::stdout(), DisableMouseCapture);
    ratatui::restore();
    result
}

/// Turns mouse capture off, then calls the hook `ratatui::init` installed.
fn install_mouse_capture_panic_hook() {
    let previous = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        let _ = execute!(io::stdout(), DisableMouseCapture);
        previous(info);
    }));
}

/// The agent between turns, or its running turn, which holds it and gives it back at the end.
/// Dropping a running turn drops its stream and its tool calls.
enum AgentState {
    Idle(Agent),
    Running(Pin<Box<dyn Future<Output = Agent>>>),
}

async fn event_loop(terminal: &mut DefaultTerminal, config: Arc<Config>) -> io::Result<()> {
    let (event_sender, mut events) = mpsc::unbounded_channel();
    // `None` only for the moment a new turn moves the agent between states.
    let mut agent = Some(AgentState::Idle(Agent::new(config, event_sender)));
    let mut terminal_events = read_terminal_events();
    let mut app = App::default();

    while !app.should_quit() {
        let mut layout = None;
        terminal.draw(|frame| layout = Some(draw(frame, &app)))?;
        if let Some(layout) = layout {
            app.apply_layout(layout);
        }

        tokio::select! {
            Some(terminal_event) = terminal_events.recv() => {
                match terminal_event? {
                    TerminalEvent::Key(key) if key.kind == KeyEventKind::Press => {
                        if let Some(new_turn) = app.handle_key(key) {
                            agent = agent.map(|state| start_turn(state, new_turn));
                        }
                    }
                    TerminalEvent::Mouse(mouse) => app.handle_mouse(mouse),
                    _ => {}
                }
            }
            Some(agent_event) = events.recv() => app.apply_event(agent_event),
            Some(idle) = turn_end(&mut agent) => agent = Some(AgentState::Idle(idle)),
            else => break,
        }
    }

    Ok(())
}

/// The `App` goes idle on the last event of a turn, which comes a moment before the turn gives
/// back the agent. A turn started in that moment runs after the one before.
fn start_turn(state: AgentState, new_turn: NewTurn) -> AgentState {
    AgentState::Running(match state {
        AgentState::Idle(mut agent) => Box::pin(async move {
            agent.run_turn(new_turn.user_message, new_turn.cancel).await;
            agent
        }),
        AgentState::Running(before) => Box::pin(async move {
            let mut agent = before.await;
            agent.run_turn(new_turn.user_message, new_turn.cancel).await;
            agent
        }),
    })
}

/// Waits for the running turn to end and gives back the agent. `None` at once if no turn runs.
async fn turn_end(agent: &mut Option<AgentState>) -> Option<Agent> {
    match agent {
        Some(AgentState::Running(turn)) => Some(turn.as_mut().await),
        _ => None,
    }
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
