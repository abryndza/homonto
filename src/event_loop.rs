use std::{io, time::Duration};

use crossterm::event::{Event, EventStream, KeyCode, KeyEventKind, KeyModifiers};
use futures_util::StreamExt;
use ratatui::{DefaultTerminal, Frame, widgets::Paragraph};
use tokio::time::{self, Interval, MissedTickBehavior};

/// About 60 frames per second: often enough to look smooth, rare enough that a burst of
/// events costs one draw instead of one per event.
const FRAME_INTERVAL: Duration = Duration::from_millis(16);

/// Runs until the user quits. Draws at most once per frame, and only after something changed.
pub(crate) async fn run(terminal: &mut DefaultTerminal) -> io::Result<()> {
    let mut terminal_events = EventStream::new();
    let mut frames = frame_interval();
    let mut dirty = true;

    loop {
        tokio::select! {
            Some(event) = terminal_events.next() => {
                if is_quit(&event?) {
                    return Ok(());
                }
                dirty = true;
            }
            _ = frames.tick(), if dirty => {
                terminal.draw(draw)?;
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

fn is_quit(event: &Event) -> bool {
    matches!(
        event,
        Event::Key(key)
            if key.kind == KeyEventKind::Press
                && key.code == KeyCode::Char('c')
                && key.modifiers.contains(KeyModifiers::CONTROL)
    )
}

fn draw(frame: &mut Frame) {
    frame.render_widget(Paragraph::new("homonto · Ctrl+C quits"), frame.area());
}
