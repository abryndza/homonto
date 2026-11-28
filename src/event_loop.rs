use std::{io, thread, time::Duration};

use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use ratatui::{DefaultTerminal, Frame, widgets::Paragraph};
use tokio::{
    sync::mpsc,
    time::{self, Interval, MissedTickBehavior},
};

/// About 60 frames per second: often enough to look smooth, rare enough that a burst of
/// events costs one draw instead of one per event.
const FRAME_INTERVAL: Duration = Duration::from_millis(16);
const TERMINAL_EVENTS_CAPACITY: usize = 64;

/// Runs until the user quits. Draws at most once per frame, and only after something changed.
pub(crate) async fn run(terminal: &mut DefaultTerminal) -> io::Result<()> {
    let mut terminal_events = read_terminal_events();
    let mut frames = frame_interval();
    let mut dirty = true;

    loop {
        tokio::select! {
            Some(event) = terminal_events.recv() => {
                if is_quit(&event?) {
                    return Ok(());
                }
                dirty = true;
            }
            _ = frames.tick(), if dirty => {
                terminal.draw(draw)?;
                dirty = false;
            }
            // The reader thread stops only after it sends an error, which ends the loop above.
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

/// `crossterm` reads the terminal with a blocking call, so it gets its own thread.
/// The thread ends after an error or once the receiver is dropped, at the next event.
fn read_terminal_events() -> mpsc::Receiver<io::Result<Event>> {
    let (sender, receiver) = mpsc::channel(TERMINAL_EVENTS_CAPACITY);

    thread::spawn(move || {
        loop {
            let event = event::read();
            let failed = event.is_err();
            if sender.blocking_send(event).is_err() || failed {
                break;
            }
        }
    });

    receiver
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
