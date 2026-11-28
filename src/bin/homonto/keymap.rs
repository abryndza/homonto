//! The only place that reads raw key codes and modifiers for shortcuts.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Command {
    Quit,
}

/// `None` means the key is no shortcut, so it goes on to the focused part, like the chat input.
pub(crate) fn command(key: KeyEvent) -> Option<Command> {
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);

    (ctrl && key.code == KeyCode::Char('c')).then_some(Command::Quit)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{ctrl, key};

    #[test]
    fn ctrl_c_is_quit() {
        assert_eq!(command(ctrl('c')), Some(Command::Quit));
    }

    #[test]
    fn plain_c_is_no_shortcut() {
        assert_eq!(command(key(KeyCode::Char('c'))), None);
    }
}
