use std::{
    collections::VecDeque,
    future::ready,
    io::{self, Write},
    time::{Duration, Instant},
};

use crossterm::{
    clipboard::CopyToClipboard,
    event::{Event, KeyEventKind},
    execute,
};
use futures_util::{Stream, StreamExt};
use homonto::agent::{AgentEvent, Command};
use ratatui::{Terminal, backend::CrosstermBackend, layout::Rect};
use tokio::{
    sync::mpsc::{Permit, Sender, UnboundedReceiver},
    time::{self, Interval, MissedTickBehavior},
};

use crate::{
    app::{App, Effect},
    keymap,
};

/// About 60 frames per second: often enough to look smooth, rare enough that a burst of
/// events costs one draw instead of one per event.
const FRAME_INTERVAL: Duration = Duration::from_millis(16);

/// The front end's ends of the channels to the agent loop.
pub(crate) struct AgentLoopChannels {
    pub commands: Sender<Command>,
    pub events: UnboundedReceiver<AgentEvent>,
}

/// The state the event loop keeps between events.
struct EventLoop {
    app: App,
    /// Commands wait here until the command channel has room, so a full channel never holds
    /// up key handling.
    outbox: VecDeque<Command>,
    dirty: bool,
    /// The area the app was last drawn in.
    screen: Rect,
}

/// Runs until the user quits. Draws at most once per frame, and only after something changed
/// or while an animation plays.
pub(crate) async fn run<W: Write>(
    terminal: &mut Terminal<CrosstermBackend<W>>,
    terminal_events: impl Stream<Item = io::Result<Event>> + Unpin,
    mut agent_loop: AgentLoopChannels,
) -> io::Result<()> {
    let mut state = EventLoop {
        app: App::default(),
        outbox: VecDeque::new(),
        dirty: true,
        screen: Rect::default(),
    };
    let mut terminal_events = terminal_events.filter(|event| ready(!is_mouse_noise(event)));
    let mut frames = frame_interval();

    loop {
        tokio::select! {
            Some(event) = terminal_events.next() => {
                if state.on_terminal_event(terminal, &event?)? == Flow::Quit {
                    return Ok(());
                }
            }
            event = agent_loop.events.recv() => {
                state.on_agent_event(event.ok_or_else(agent_loop_stopped)?);
            }
            permit = agent_loop.commands.reserve(), if !state.outbox.is_empty() => {
                state.send_next_command(permit.map_err(|_closed| agent_loop_stopped())?);
            }
            now = frames.tick(), if state.dirty || state.app.is_animating() => {
                state.draw(terminal, now.into_std())?;
            }
            // `EventStream` never ends, so this runs only if that changes in `crossterm`.
            else => return Ok(()),
        }
    }
}

/// The agent loop ends only once the front end drops its ends of the channels, so it must
/// have panicked. Messages typed after that would go nowhere.
fn agent_loop_stopped() -> io::Error {
    io::Error::other("the agent loop stopped")
}

/// Mouse capture reports every move and release too. Only a left click and the wheel
/// matter, and each of the rest would cost a redraw.
fn is_mouse_noise(event: &io::Result<Event>) -> bool {
    matches!(
        event,
        Ok(Event::Mouse(mouse)) if keymap::click(*mouse).is_none() && keymap::wheel(*mouse).is_none()
    )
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
        dispatch(&mut self.app, event, self.screen)
            .map_or(Ok(Flow::Continue), |effect| self.apply(terminal, effect))
    }

    fn on_agent_event(&mut self, event: AgentEvent) {
        self.app.handle_agent_event(event);
        self.dirty = true;
    }

    fn send_next_command(&mut self, permit: Permit<'_, Command>) {
        if let Some(command) = self.outbox.pop_front() {
            permit.send(command);
        }
    }

    fn draw<W: Write>(
        &mut self,
        terminal: &mut Terminal<CrosstermBackend<W>>,
        now: Instant,
    ) -> io::Result<()> {
        self.app.advance_animations(now);
        self.screen = terminal
            .draw(|frame| frame.render_widget(&mut self.app, frame.area()))?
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
            Effect::Send(command) => self.outbox.push_back(command),
        }
        Ok(Flow::Continue)
    }
}

/// Key presses, pastes and mouse events reach the app; a resize needs no more than the redraw that
/// follows every event. A key release is ignored, so a key does not act twice on terminals that
/// report releases.
#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "the other terminal events need nothing from the app"
)]
fn dispatch(app: &mut App, event: &Event, screen: Rect) -> Option<Effect> {
    match event {
        Event::Key(key) if key.kind == KeyEventKind::Press => app.handle_key(*key),
        Event::Paste(text) => {
            app.handle_paste(text);
            None
        }
        Event::Mouse(mouse) => {
            app.handle_mouse(*mouse, screen, Instant::now());
            None
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, MouseButton, MouseEventKind};
    use futures_util::stream;
    use ratatui::{TerminalOptions, Viewport};
    use tokio::{
        sync::mpsc::{self, Receiver, UnboundedSender},
        time::timeout,
    };

    use super::*;
    use crate::test_support::{ctrl, key, mouse};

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
    async fn messages_wait_for_room_and_go_out_in_order() {
        let (agent_loop, mut commands, _events) = agent_loop_with_room_for(1);
        let events = typed_messages(&["first", "second", "third"]);

        let received = async {
            let mut received = Vec::new();
            while received.len() < 3 {
                received.push(commands.recv().await);
            }
            received
        };
        let received = tokio::select! {
            result = run_with(events, agent_loop) => panic!("the event loop ended: {result:?}"),
            received = timeout(TIMEOUT, received) => received,
        };

        assert_eq!(
            received.expect("the messages never arrived"),
            ["first", "second", "third"].map(|text| Some(Command::UserMessage(text.to_owned())))
        );
    }

    #[tokio::test]
    async fn the_loop_fails_when_the_agent_loop_stops_sending_events() {
        let (agent_loop, _unread_commands, events) = agent_loop_with_room_for(1);
        drop(events);

        let result = timeout(TIMEOUT, run_with(Vec::new(), agent_loop)).await;

        assert!(matches!(result, Ok(Err(_))), "the loop went on: {result:?}");
    }

    #[tokio::test]
    async fn a_message_fails_the_loop_when_the_agent_loop_stops_reading_commands() {
        let (agent_loop, commands, _events) = agent_loop_with_room_for(1);
        drop(commands);

        let result = timeout(TIMEOUT, run_with(typed_messages(&["Hi"]), agent_loop)).await;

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

    /// The receiver of the commands and the sender of the events stand in for the agent loop;
    /// nothing sends events.
    #[expect(
        clippy::disallowed_methods,
        reason = "the channel of the real agent loop is unbounded too, and nothing sends on it"
    )]
    fn agent_loop_with_room_for(
        commands: usize,
    ) -> (
        AgentLoopChannels,
        Receiver<Command>,
        UnboundedSender<AgentEvent>,
    ) {
        let (command_sender, command_receiver) = mpsc::channel(commands);
        let (event_sender, events) = mpsc::unbounded_channel();
        let agent_loop = AgentLoopChannels {
            commands: command_sender,
            events,
        };
        (agent_loop, command_receiver, event_sender)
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

    #[test]
    fn pressing_ctrl_c_quits() {
        let mut app = App::default();

        let effect = dispatch(&mut app, &Event::Key(ctrl('c')), Rect::default());

        assert!(matches!(effect, Some(Effect::Quit)));
    }

    #[test]
    fn releasing_ctrl_c_does_nothing() {
        let mut app = App::default();

        let effect = dispatch(&mut app, &Event::Key(released(ctrl('c'))), Rect::default());

        assert!(effect.is_none());
    }

    #[test]
    fn clicks_and_the_wheel_are_no_mouse_noise() {
        let events = [
            MouseEventKind::Down(MouseButton::Left),
            MouseEventKind::ScrollUp,
            MouseEventKind::ScrollDown,
        ];

        for kind in events {
            let event = Ok(Event::Mouse(mouse(kind, 6, 3)));
            assert!(!is_mouse_noise(&event), "{kind:?} is noise");
        }
    }

    #[test]
    fn moves_and_releases_are_mouse_noise() {
        let events = [MouseEventKind::Moved, MouseEventKind::Up(MouseButton::Left)];

        for kind in events {
            let event = Ok(Event::Mouse(mouse(kind, 6, 3)));
            assert!(is_mouse_noise(&event), "{kind:?} is no noise");
        }
    }

    fn released(key: KeyEvent) -> KeyEvent {
        KeyEvent {
            kind: KeyEventKind::Release,
            ..key
        }
    }
}
