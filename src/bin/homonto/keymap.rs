//! The only place that reads raw key codes, modifiers and mouse buttons.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Position;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Shortcut {
    /// Ctrl+C: copies the selection if there is one, otherwise quits.
    Interrupt,
    /// Escape: stops the current response.
    Cancel,
    /// Enter.
    Submit,
    /// Shift+Enter, or Ctrl+J in terminals that send Shift+Enter as Enter.
    InsertNewline,
    /// `PageUp`.
    ScrollPageUp,
    /// `PageDown`.
    ScrollPageDown,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Wheel {
    Up,
    Down,
}

/// `None` means the key is no shortcut, so it goes on to the chat input.
#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "every key not listed is no shortcut"
)]
pub(crate) fn shortcut(key: KeyEvent) -> Option<Shortcut> {
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    let shift = key.modifiers.contains(KeyModifiers::SHIFT);

    match key.code {
        KeyCode::Char('c') if ctrl => Some(Shortcut::Interrupt),
        KeyCode::Char('j') if ctrl => Some(Shortcut::InsertNewline),
        KeyCode::Esc => Some(Shortcut::Cancel),
        KeyCode::Enter if shift => Some(Shortcut::InsertNewline),
        KeyCode::Enter => Some(Shortcut::Submit),
        KeyCode::PageUp => Some(Shortcut::ScrollPageUp),
        KeyCode::PageDown => Some(Shortcut::ScrollPageDown),
        _ => None,
    }
}

/// The cell a left click landed on. `None` for any other mouse event: a move, a scroll, a
/// release or another button.
pub(crate) fn click(mouse: MouseEvent) -> Option<Position> {
    let is_left_click = mouse.kind == MouseEventKind::Down(MouseButton::Left);
    is_left_click.then(|| Position::new(mouse.column, mouse.row))
}

/// `None` for any mouse event but a turn of the wheel up or down.
#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "every other mouse event is no turn of the wheel"
)]
pub(crate) const fn wheel(mouse: MouseEvent) -> Option<Wheel> {
    match mouse.kind {
        MouseEventKind::ScrollUp => Some(Wheel::Up),
        MouseEventKind::ScrollDown => Some(Wheel::Down),
        _ => None,
    }
}

/// Mouse capture reports every move and release too, but only a left click and the wheel do
/// anything.
pub(crate) fn is_mouse_noise(mouse: MouseEvent) -> bool {
    click(mouse).is_none() && wheel(mouse).is_none()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{ctrl, key, left_click, mouse, shift};

    #[test]
    fn ctrl_c_is_interrupt() {
        assert_eq!(shortcut(ctrl('c')), Some(Shortcut::Interrupt));
    }

    #[test]
    fn escape_is_cancel() {
        assert_eq!(shortcut(key(KeyCode::Esc)), Some(Shortcut::Cancel));
    }

    #[test]
    fn enter_is_submit() {
        assert_eq!(shortcut(key(KeyCode::Enter)), Some(Shortcut::Submit));
    }

    #[test]
    fn shift_enter_inserts_a_newline() {
        assert_eq!(
            shortcut(shift(KeyCode::Enter)),
            Some(Shortcut::InsertNewline)
        );
    }

    #[test]
    fn ctrl_j_inserts_a_newline() {
        assert_eq!(shortcut(ctrl('j')), Some(Shortcut::InsertNewline));
    }

    #[test]
    fn plain_c_is_no_shortcut() {
        assert_eq!(shortcut(key(KeyCode::Char('c'))), None);
    }

    #[test]
    fn plain_j_is_no_shortcut() {
        assert_eq!(shortcut(key(KeyCode::Char('j'))), None);
    }

    #[test]
    fn page_up_scrolls_a_page_up() {
        assert_eq!(shortcut(key(KeyCode::PageUp)), Some(Shortcut::ScrollPageUp));
    }

    #[test]
    fn page_down_scrolls_a_page_down() {
        assert_eq!(
            shortcut(key(KeyCode::PageDown)),
            Some(Shortcut::ScrollPageDown)
        );
    }

    #[test]
    fn the_wheel_turns_up_or_down() {
        assert_eq!(
            wheel(mouse(MouseEventKind::ScrollUp, 6, 3)),
            Some(Wheel::Up)
        );
        assert_eq!(
            wheel(mouse(MouseEventKind::ScrollDown, 6, 3)),
            Some(Wheel::Down)
        );
    }

    #[test]
    fn other_mouse_events_are_no_wheel() {
        let events = [
            MouseEventKind::Down(MouseButton::Left),
            MouseEventKind::Moved,
            MouseEventKind::ScrollLeft,
        ];

        for kind in events {
            assert_eq!(wheel(mouse(kind, 6, 3)), None, "{kind:?} is a wheel");
        }
    }

    #[test]
    fn left_click_is_a_click_where_it_landed() {
        assert_eq!(click(left_click(6, 3)), Some(Position::new(6, 3)));
    }

    #[test]
    fn other_mouse_events_are_no_click() {
        let events = [
            MouseEventKind::Down(MouseButton::Right),
            MouseEventKind::Up(MouseButton::Left),
            MouseEventKind::Moved,
            MouseEventKind::ScrollDown,
        ];

        for kind in events {
            assert_eq!(click(mouse(kind, 6, 3)), None, "{kind:?} is a click");
        }
    }
    #[test]
    fn clicks_and_the_wheel_are_no_mouse_noise() {
        let events = [
            MouseEventKind::Down(MouseButton::Left),
            MouseEventKind::ScrollUp,
            MouseEventKind::ScrollDown,
        ];

        for kind in events {
            assert!(!is_mouse_noise(mouse(kind, 6, 3)), "{kind:?} is noise");
        }
    }

    #[test]
    fn moves_and_releases_are_mouse_noise() {
        let events = [MouseEventKind::Moved, MouseEventKind::Up(MouseButton::Left)];

        for kind in events {
            assert!(is_mouse_noise(mouse(kind, 6, 3)), "{kind:?} is no noise");
        }
    }
}
