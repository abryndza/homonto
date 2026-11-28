use std::{io, time::Duration};

use crossterm::event::{Event, EventStream, KeyEventKind};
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
                if on_terminal_event(&mut app, &event?) == Some(Effect::Quit) {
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

/// Only key presses reach the app: a resize needs no more than the redraw that follows every event.
fn on_terminal_event(app: &mut App, event: &Event) -> Option<Effect> {
    if let Event::Key(key) = event
        && key.kind == KeyEventKind::Press
    {
        return app.handle_key(*key);
    }
    None
}
