use std::{
    future::ready,
    io::{self, Write},
    time::{Duration, Instant},
};

use crossterm::{clipboard::CopyToClipboard, event::Event, execute};
use futures_util::{Stream, StreamExt};
use ratatui::{Terminal, backend::CrosstermBackend, layout::Rect};
use tokio::time::{self, Interval, MissedTickBehavior};

use crate::{
    agent_loop_channels::AgentLoopChannels,
    app::{App, Effect},
    keymap,
};

/// About 60 frames per second: often enough to look smooth, rare enough that a burst of
/// events costs one draw instead of one per event.
const FRAME_INTERVAL: Duration = Duration::from_millis(16);

/// The state the event loop keeps between events.
struct EventLoop {
    app: App,
    agent_loop: AgentLoopChannels,
    dirty: bool,
    /// The area the app was last drawn in.
    screen: Rect,
}

/// Runs until the user quits. Draws at most once per frame, and only after something changed
/// or while an animation plays.
pub(crate) async fn run<W: Write>(
    terminal: &mut Terminal<CrosstermBackend<W>>,
    terminal_events: impl Stream<Item = io::Result<Event>> + Unpin,
    agent_loop: AgentLoopChannels,
) -> io::Result<()> {
    let mut state = EventLoop {
        app: App::default(),
        agent_loop,
        dirty: true,
        screen: Rect::default(),
    };
    let mut terminal_events = terminal_events.filter(|event| ready(!is_noise(event)));
    let mut frames = frame_interval();

    loop {
        tokio::select! {
            Some(event) = terminal_events.next() => {
                if state.on_terminal_event(terminal, &event?)? == Flow::Quit {
                    return Ok(());
                }
            }
            // The history shows none of the agent loop's events yet.
            event = state.agent_loop.next_event() => {
                event?;
            }
            now = frames.tick(), if state.dirty || state.app.is_animating() => {
                state.draw(terminal, now.into_std())?;
            }
        }
    }
}

/// An event that changes nothing on the screen would still cost a redraw.
fn is_noise(event: &io::Result<Event>) -> bool {
    matches!(event, Ok(Event::Mouse(mouse)) if keymap::is_mouse_noise(*mouse))
}

/// After a pause the first tick fires at once, then `Delay` keeps the next ones a frame
/// apart instead of catching up with a burst.
fn frame_interval() -> Interval {
    let mut frames = time::interval(FRAME_INTERVAL);
    frames.set_missed_tick_behavior(MissedTickBehavior::Delay);
    frames
}

#[derive(PartialEq, Eq)]
enum Flow {
    Continue,
    Quit,
}

impl EventLoop {
    fn on_terminal_event<W: Write>(
        &mut self,
        terminal: &mut Terminal<CrosstermBackend<W>>,
        event: &Event,
    ) -> io::Result<Flow> {
        self.dirty = true;
        self.app
            .handle_terminal_event(event, self.screen, Instant::now())
            .map_or(Ok(Flow::Continue), |effect| self.apply(terminal, effect))
    }

    fn draw<W: Write>(
        &mut self,
        terminal: &mut Terminal<CrosstermBackend<W>>,
        now: Instant,
    ) -> io::Result<()> {
        self.app.advance_animations(now);
        self.screen = terminal
            .draw(|frame| frame.render_widget(&self.app, frame.area()))?
            .area;
        self.dirty = false;
        Ok(())
    }

    fn apply<W: Write>(
        &mut self,
        terminal: &mut Terminal<CrosstermBackend<W>>,
        effect: Effect,
    ) -> io::Result<Flow> {
        match effect {
            Effect::Quit => return Ok(Flow::Quit),
            Effect::CopyToClipboard(text) => {
                // OSC 52: the terminal puts the text on the system clipboard, also over SSH.
                execute!(
                    terminal.backend_mut(),
                    CopyToClipboard::to_clipboard_from(text)
                )?;
            }
            Effect::Send(command) => self.agent_loop.send(command),
        }
        Ok(Flow::Continue)
    }
}

#[cfg(test)]
mod tests {
    use crossterm::event::KeyCode;
    use futures_util::stream;
    use homonto::agent::Command;
    use ratatui::{TerminalOptions, Viewport};
    use tokio::time::timeout;

    use super::*;
    use crate::test_support::{agent_loop_with_room_for, ctrl, key};

    /// Much longer than the loop needs, so only a stuck loop runs into it.
    const TIMEOUT: Duration = Duration::from_secs(5);

    #[tokio::test]
    async fn keys_still_work_while_the_command_channel_is_full() {
        let (agent_loop, _unread_commands, _events) = agent_loop_with_room_for(1);
        let mut events = typed_messages(&["first", "second"]);
        events.push(Event::Key(ctrl('c')));

        let quit = timeout(TIMEOUT, run_with(events, agent_loop)).await;

        assert!(matches!(quit, Ok(Ok(()))), "Ctrl+C did not quit: {quit:?}");
    }

    #[tokio::test]
    async fn a_typed_message_reaches_the_agent_loop() {
        let (agent_loop, mut commands, _events) = agent_loop_with_room_for(1);

        let command = tokio::select! {
            result = run_with(typed_messages(&["Hi"]), agent_loop) => {
                panic!("the event loop ended: {result:?}")
            }
            command = timeout(TIMEOUT, commands.recv()) => command,
        };

        assert_eq!(
            command.expect("the message never arrived"),
            Some(Command::UserMessage("Hi".to_owned()))
        );
    }

    #[tokio::test]
    async fn the_loop_fails_when_the_agent_loop_stops() {
        let (agent_loop, _unread_commands, events) = agent_loop_with_room_for(1);
        drop(events);

        let result = timeout(TIMEOUT, run_with(Vec::new(), agent_loop)).await;

        assert!(matches!(result, Ok(Err(_))), "the loop went on: {result:?}");
    }

    /// The loop on a terminal that writes into memory. The terminal events end with `events`,
    /// but the loop goes on until it quits.
    async fn run_with(events: Vec<Event>, agent_loop: AgentLoopChannels) -> io::Result<()> {
        let backend = CrosstermBackend::new(Vec::new());
        let viewport = Viewport::Fixed(Rect::new(0, 0, 40, 10));
        let mut terminal = Terminal::with_options(backend, TerminalOptions { viewport })?;
        let events = stream::iter(events.into_iter().map(Ok)).chain(stream::pending());
        run(&mut terminal, events, agent_loop).await
    }

    /// Each message typed into the chat input and sent with Enter.
    fn typed_messages(messages: &[&str]) -> Vec<Event> {
        messages
            .iter()
            .flat_map(|message| {
                let typing = message
                    .chars()
                    .map(|character| key(KeyCode::Char(character)));
                typing.chain([key(KeyCode::Enter)])
            })
            .map(Event::Key)
            .collect()
    }
}
