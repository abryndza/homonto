use std::{io, time::Duration};

use crossterm::{
    clipboard::CopyToClipboard,
    event::{Event, EventStream, KeyEventKind},
    execute,
};
use futures_util::StreamExt;
use ratatui::DefaultTerminal;
use tokio::time::{self, Interval, MissedTickBehavior};

use crate::app::{App, Effect};

/// About 60 frames per second: often enough to look smooth, rare enough that a burst of
/// events costs one draw instead of one per event.
const FRAME_INTERVAL: Duration = Duration::from_millis(16);

/// Runs until the user quits. Draws at most once per frame, and only after something changed.
pub(crate) async fn run(terminal: &mut DefaultTerminal) -> io::Result<()> {
    let mut app = App::default();
    let mut terminal_events = EventStream::new();
    let mut frames = frame_interval();
    let mut dirty = true;

    loop {
        tokio::select! {
            Some(event) = terminal_events.next() => {
                if on_terminal_event(terminal, &mut app, &event?)? == Flow::Quit {
                    return Ok(());
                }
                dirty = true;
            }
            _ = frames.tick(), if dirty => {
                terminal.draw(|frame| frame.render_widget(&app, frame.area()))?;
                dirty = false;
            }
            // `EventStream` never ends, so this runs only if that changes in `crossterm`.
            else => return Ok(()),
        }
    }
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

/// Key presses and pastes reach the app; a resize needs no more than the redraw that follows
/// every event.
#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "the other terminal events need nothing from the app"
)]
fn on_terminal_event(
    terminal: &mut DefaultTerminal,
    app: &mut App,
    event: &Event,
) -> io::Result<Flow> {
    let effect = match event {
        Event::Key(key) if key.kind == KeyEventKind::Press => app.handle_key(*key),
        Event::Paste(text) => {
            app.handle_paste(text);
            None
        }
        _ => None,
    };

    effect.map_or(Ok(Flow::Continue), |effect| apply(terminal, effect))
}

fn apply(terminal: &mut DefaultTerminal, effect: Effect) -> io::Result<Flow> {
    match effect {
        Effect::Quit => Ok(Flow::Quit),
        Effect::CopyToClipboard(text) => {
            // OSC 52: the terminal puts the text on the system clipboard, also over SSH.
            execute!(
                terminal.backend_mut(),
                CopyToClipboard::to_clipboard_from(text)
            )?;
            Ok(Flow::Continue)
        }
    }
}
