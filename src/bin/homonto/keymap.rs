//! The only place that reads raw key codes and modifiers for shortcuts.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Command {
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
pub(crate) fn command(key: KeyEvent) -> Option<Command> {
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    let shift = key.modifiers.contains(KeyModifiers::SHIFT);

    match key.code {
        KeyCode::Char('c') if ctrl => Some(Command::Interrupt),
        KeyCode::Char('j') if ctrl => Some(Command::InsertNewline),
        KeyCode::Enter if shift => Some(Command::InsertNewline),
        KeyCode::Enter => Some(Command::Submit),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{ctrl, key, shift};

    #[test]
    fn ctrl_c_is_interrupt() {
        assert_eq!(command(ctrl('c')), Some(Command::Interrupt));
    }

    #[test]
    fn enter_is_submit() {
        assert_eq!(command(key(KeyCode::Enter)), Some(Command::Submit));
    }

    #[test]
    fn shift_enter_inserts_a_newline() {
        assert_eq!(command(shift(KeyCode::Enter)), Some(Command::InsertNewline));
    }

    #[test]
    fn ctrl_j_inserts_a_newline() {
        assert_eq!(command(ctrl('j')), Some(Command::InsertNewline));
    }

    #[test]
    fn plain_c_is_no_shortcut() {
        assert_eq!(command(key(KeyCode::Char('c'))), None);
    }

    #[test]
    fn plain_j_is_no_shortcut() {
        assert_eq!(command(key(KeyCode::Char('j'))), None);
    }
}
