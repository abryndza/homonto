use std::{
    future::ready,
    io,
    time::{Duration, Instant},
};

use crossterm::{
    clipboard::CopyToClipboard,
    event::{Event, EventStream, KeyEventKind, MouseButton, MouseEvent, MouseEventKind},
    execute,
};
use futures_util::StreamExt;
use ratatui::{
    DefaultTerminal,
    layout::{Position, Rect},
};
use tokio::time::{self, Interval, MissedTickBehavior};

use crate::app::{App, Effect};

/// About 60 frames per second: often enough to look smooth, rare enough that a burst of
/// events costs one draw instead of one per event.
const FRAME_INTERVAL: Duration = Duration::from_millis(16);

/// Runs until the user quits. Draws at most once per frame, and only after something changed
/// or while an animation plays.
pub(crate) async fn run(terminal: &mut DefaultTerminal) -> io::Result<()> {
    let mut app = App::default();
    let mut terminal_events = EventStream::new().filter(|event| ready(!is_mouse_noise(event)));
    let mut frames = frame_interval();
    let mut dirty = true;
    let mut screen = Rect::default();

    loop {
        tokio::select! {
            Some(event) = terminal_events.next() => {
                if on_terminal_event(terminal, &mut app, &event?, screen)? == Flow::Quit {
                    return Ok(());
                }
                dirty = true;
            }
            now = frames.tick(), if dirty || app.is_animating() => {
                app.advance_animations(now.into_std());
                screen = terminal.draw(|frame| frame.render_widget(&app, frame.area()))?.area;
                dirty = false;
            }
            // `EventStream` never ends, so this runs only if that changes in `crossterm`.
            else => return Ok(()),
        }
    }
}

/// Mouse capture reports every move, scroll and release too. Only a left click matters,
/// and each of the rest would cost a redraw.
fn is_mouse_noise(event: &io::Result<Event>) -> bool {
    matches!(
        event,
        Ok(Event::Mouse(mouse)) if !is_left_click(*mouse)
    )
}

fn is_left_click(mouse: MouseEvent) -> bool {
    mouse.kind == MouseEventKind::Down(MouseButton::Left)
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

/// `screen` is the area the app was last drawn in.
fn on_terminal_event(
    terminal: &mut DefaultTerminal,
    app: &mut App,
    event: &Event,
    screen: Rect,
) -> io::Result<Flow> {
    dispatch(app, event, screen).map_or(Ok(Flow::Continue), |effect| apply(terminal, effect))
}

/// Key presses, pastes and clicks reach the app; a resize needs no more than the redraw that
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
        Event::Mouse(mouse) if is_left_click(*mouse) => {
            let position = Position::new(mouse.column, mouse.row);
            app.handle_click(position, screen, Instant::now());
            None
        }
        _ => None,
    }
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

#[cfg(test)]
mod tests {
    use crossterm::event::{KeyEvent, KeyEventKind};

    use super::*;
    use crate::test_support::ctrl;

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

    fn released(key: KeyEvent) -> KeyEvent {
        KeyEvent {
            kind: KeyEventKind::Release,
            ..key
        }
    }
}
