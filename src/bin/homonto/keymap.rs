//! The only place that reads raw key codes, modifiers and mouse buttons.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Position;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Shortcut {
    /// Ctrl+C: copies the selection if there is one, otherwise quits.
    Interrupt,
    /// Enter.
    Submit,
    /// Shift+Enter, or Ctrl+J in terminals that send Shift+Enter as Enter.
    InsertNewline,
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
        KeyCode::Enter if shift => Some(Shortcut::InsertNewline),
        KeyCode::Enter => Some(Shortcut::Submit),
        _ => None,
    }
}

/// The cell a left click landed on. `None` for any other mouse event: a move, a scroll, a
/// release or another button.
pub(crate) fn click(mouse: MouseEvent) -> Option<Position> {
    let is_left_click = mouse.kind == MouseEventKind::Down(MouseButton::Left);
    is_left_click.then(|| Position::new(mouse.column, mouse.row))
}

/// Mouse capture reports every move, scroll and release too, but only a left click does
/// anything.
pub(crate) fn is_mouse_noise(mouse: MouseEvent) -> bool {
    click(mouse).is_none()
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
    fn clicks_are_no_mouse_noise() {
        assert!(!is_mouse_noise(left_click(6, 3)));
    }

    #[test]
    fn moves_and_releases_are_mouse_noise() {
        let events = [MouseEventKind::Moved, MouseEventKind::Up(MouseButton::Left)];

        for kind in events {
            assert!(is_mouse_noise(mouse(kind, 6, 3)), "{kind:?} is no noise");
        }
    }
}
