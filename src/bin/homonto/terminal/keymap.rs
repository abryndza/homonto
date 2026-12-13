//! The only place that reads raw key codes, modifiers and mouse buttons for shortcuts.

use crossterm::event::{
    Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::Position;

use crate::terminal::Input;

/// `None` for an event the app doesn't need. A key release is one, so a key does not act
/// twice on terminals that report releases.
pub(super) fn input(event: Event) -> Option<Input> {
    match event {
        Event::Key(key) if key.kind == KeyEventKind::Press => Some(key_input(key)),
        Event::Paste(text) => Some(Input::Paste(text)),
        Event::Mouse(mouse) => click(mouse).map(Input::Click),
        Event::Resize(..) => Some(Input::Resize),
        Event::Key(_) | Event::FocusGained | Event::FocusLost => None,
    }
}

#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "every key not listed is no shortcut"
)]
fn key_input(key: KeyEvent) -> Input {
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    let shift = key.modifiers.contains(KeyModifiers::SHIFT);

    match key.code {
        KeyCode::Char('c') if ctrl => Input::Interrupt,
        KeyCode::Char('j') if ctrl => Input::InsertNewline,
        KeyCode::Enter if shift => Input::InsertNewline,
        KeyCode::Enter => Input::Submit,
        KeyCode::Esc => Input::Cancel,
        _ => Input::Key(key),
    }
}

/// Mouse capture reports every move, scroll and release too. Only a left click matters,
/// and each of the rest would cost a redraw.
fn click(mouse: MouseEvent) -> Option<Position> {
    let is_left_click = mouse.kind == MouseEventKind::Down(MouseButton::Left);
    is_left_click.then(|| Position::new(mouse.column, mouse.row))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{ctrl, key, left_click, mouse, shift};

    #[test]
    fn ctrl_c_is_interrupt() {
        assert_eq!(press(ctrl('c')), Some(Input::Interrupt));
    }

    #[test]
    fn releasing_ctrl_c_is_no_input() {
        let released = KeyEvent {
            kind: KeyEventKind::Release,
            ..ctrl('c')
        };

        assert_eq!(input(Event::Key(released)), None);
    }

    #[test]
    fn enter_is_submit() {
        assert_eq!(press(key(KeyCode::Enter)), Some(Input::Submit));
    }

    #[test]
    fn shift_enter_inserts_a_newline() {
        assert_eq!(press(shift(KeyCode::Enter)), Some(Input::InsertNewline));
    }

    #[test]
    fn ctrl_j_inserts_a_newline() {
        assert_eq!(press(ctrl('j')), Some(Input::InsertNewline));
    }

    #[test]
    fn escape_cancels() {
        assert_eq!(press(key(KeyCode::Esc)), Some(Input::Cancel));
    }

    #[test]
    fn plain_c_is_no_shortcut() {
        let c = key(KeyCode::Char('c'));

        assert_eq!(press(c), Some(Input::Key(c)));
    }

    #[test]
    fn plain_j_is_no_shortcut() {
        let j = key(KeyCode::Char('j'));

        assert_eq!(press(j), Some(Input::Key(j)));
    }

    #[test]
    fn left_click_is_a_click_where_it_landed() {
        let click = input(Event::Mouse(left_click(6, 3)));

        assert_eq!(click, Some(Input::Click(Position::new(6, 3))));
    }

    #[test]
    fn other_mouse_events_are_no_input() {
        let events = [
            MouseEventKind::Down(MouseButton::Right),
            MouseEventKind::Up(MouseButton::Left),
            MouseEventKind::Moved,
            MouseEventKind::ScrollDown,
        ];

        for kind in events {
            let event = Event::Mouse(mouse(kind, 6, 3));
            assert_eq!(input(event), None, "{kind:?} is an input");
        }
    }

    fn press(key: KeyEvent) -> Option<Input> {
        input(Event::Key(key))
    }
}
