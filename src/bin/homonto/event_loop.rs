use std::{
    future::ready,
    io,
    time::{Duration, Instant},
};

use crossterm::event::Event;
use futures_util::{Stream, StreamExt};
use homonto::agent::AgentEvent;
use tokio::{
    io::AsyncWrite,
    time::{self, Interval, MissedTickBehavior},
};

use crate::{
    agent_loop_channels::AgentLoopChannels,
    app::{App, Effect},
    keymap,
    screen::Screen,
};

/// About 60 frames per second: often enough to look smooth, rare enough that a burst of
/// events costs one draw instead of one per event.
const FRAME_INTERVAL: Duration = Duration::from_millis(16);

/// The state the event loop keeps between events.
struct EventLoop<W> {
    app: App,
    agent_loop: AgentLoopChannels,
    screen: Screen<W>,
    dirty: bool,
}

/// Runs until the user quits. Draws at most once per frame, and only after something changed
/// or while an animation plays.
pub(crate) async fn run<W: AsyncWrite + Unpin>(
    screen: Screen<W>,
    terminal_events: impl Stream<Item = io::Result<Event>> + Unpin,
    agent_loop: AgentLoopChannels,
) -> io::Result<()> {
    let mut state = EventLoop {
        app: App::default(),
        agent_loop,
        screen,
        dirty: true,
    };

    let result = state.run(terminal_events).await;

    // A frame still on its way would land in the user's shell after the app is gone.
    let flushed = state.screen.flush().await;
    result.and(flushed)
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

impl<W: AsyncWrite + Unpin> EventLoop<W> {
    async fn run(
        &mut self,
        terminal_events: impl Stream<Item = io::Result<Event>> + Unpin,
    ) -> io::Result<()> {
        // Mouse noise changes nothing on the screen but would still cost a redraw.
        let mut terminal_events = terminal_events.filter(|event| {
            ready(!matches!(event, Ok(Event::Mouse(mouse)) if keymap::is_mouse_noise(*mouse)))
        });
        let mut frames = frame_interval();

        loop {
            tokio::select! {
                Some(event) = terminal_events.next() => {
                    if self.on_terminal_event(&event?)? == Flow::Quit {
                        return Ok(());
                    }
                }
                event = self.agent_loop.next_event() => self.on_agent_event(event?),
                flushed = self.screen.flush(), if !self.screen.is_flushed() => flushed?,
                now = frames.tick(), if self.needs_frame() => self.draw(now.into_std())?,
            }
        }
    }

    fn on_terminal_event(&mut self, event: &Event) -> io::Result<Flow> {
        self.dirty = true;
        self.app
            .handle_terminal_event(event, self.screen.area(), Instant::now())
            .map_or(Ok(Flow::Continue), |effect| self.apply(effect))
    }

    fn on_agent_event(&mut self, event: AgentEvent) {
        self.app.handle_agent_event(event);
        self.dirty = true;
    }

    /// While the terminal still takes the last frame, changes wait for the next one instead
    /// of piling up in memory as frames.
    fn needs_frame(&self) -> bool {
        self.screen.is_flushed() && (self.dirty || self.app.is_animating())
    }

    fn draw(&mut self, now: Instant) -> io::Result<()> {
        self.app.advance_animations(now);
        self.screen.draw(&mut self.app)?;
        self.dirty = false;
        Ok(())
    }

    fn apply(&mut self, effect: Effect) -> io::Result<Flow> {
        match effect {
            Effect::Quit => return Ok(Flow::Quit),
            Effect::CopyToClipboard(text) => self.screen.copy_to_clipboard(&text)?,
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
    use ratatui::{Viewport, layout::Rect};
    use tokio::{
        io::{AsyncReadExt, duplex},
        time::timeout,
    };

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

    #[tokio::test]
    async fn keys_still_work_while_the_terminal_takes_no_output() {
        let (agent_loop, mut commands, _events) = agent_loop_with_room_for(1);
        let (output, _unread_output) = duplex(1);
        let mut state = event_loop(output, agent_loop);
        state.draw(Instant::now()).unwrap();

        let command = tokio::select! {
            result = state.run(terminal_events(typed_messages(&["Hi"]))) => {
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
    async fn the_next_frame_waits_until_the_terminal_took_the_last_one() {
        let (agent_loop, _unread_commands, _events) = agent_loop_with_room_for(1);
        let mut state = event_loop(Vec::new(), agent_loop);
        state.draw(Instant::now()).unwrap();
        state
            .on_terminal_event(&Event::Key(key(KeyCode::Char('a'))))
            .unwrap();

        assert!(!state.needs_frame());
        state.screen.flush().await.unwrap();
        assert!(state.needs_frame());
    }

    #[tokio::test]
    async fn a_drawn_app_needs_no_other_frame() {
        let (agent_loop, _unread_commands, _events) = agent_loop_with_room_for(1);
        let mut state = event_loop(Vec::new(), agent_loop);

        state.draw(Instant::now()).unwrap();
        state.screen.flush().await.unwrap();

        assert!(!state.needs_frame());
    }

    #[tokio::test]
    async fn quitting_writes_the_last_frame_to_the_end() {
        let (agent_loop, _unread_commands, _events) = agent_loop_with_room_for(1);
        let (output, mut terminal) = duplex(4);
        let mut screen = Screen::new(output, VIEWPORT).unwrap();
        screen.draw("Goodbye").unwrap();

        let quit = run(
            screen,
            terminal_events(vec![Event::Key(ctrl('c'))]),
            agent_loop,
        );
        let mut received = String::new();
        let (quit, read) = timeout(TIMEOUT, async {
            tokio::join!(quit, terminal.read_to_string(&mut received))
        })
        .await
        .expect("the event loop did not quit");

        quit.unwrap();
        read.unwrap();
        assert!(received.contains("Goodbye"), "got {received:?}");
    }

    const VIEWPORT: Viewport = Viewport::Fixed(Rect::new(0, 0, 40, 10));

    /// The loop on a terminal that writes into memory.
    async fn run_with(events: Vec<Event>, agent_loop: AgentLoopChannels) -> io::Result<()> {
        let screen = Screen::new(Vec::new(), VIEWPORT)?;
        run(screen, terminal_events(events), agent_loop).await
    }

    fn event_loop<W: AsyncWrite + Unpin>(output: W, agent_loop: AgentLoopChannels) -> EventLoop<W> {
        EventLoop {
            app: App::default(),
            agent_loop,
            screen: Screen::new(output, VIEWPORT).unwrap(),
            dirty: true,
        }
    }

    /// The stream goes on without events after the last one, like a terminal nobody types in.
    fn terminal_events(events: Vec<Event>) -> impl Stream<Item = io::Result<Event>> + Unpin {
        stream::iter(events.into_iter().map(Ok)).chain(stream::pending())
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
