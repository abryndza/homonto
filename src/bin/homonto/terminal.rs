//! Terminal setup beyond what `ratatui::init` does.

use std::io::{self, stdout};

use crossterm::{
    event::{KeyboardEnhancementFlags, PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags},
    execute,
    terminal::supports_keyboard_enhancement,
};

/// Lets the terminal report Shift+Enter apart from Enter. Dropping it turns that off again.
pub(crate) struct KeyboardEnhancement;

impl KeyboardEnhancement {
    /// `None` if the terminal doesn't support it; then Shift+Enter arrives as Enter.
    /// Blocks while it asks the terminal, so call it before the event loop reads events.
    pub(crate) fn enable() -> io::Result<Option<Self>> {
        // A terminal that doesn't answer the query in time (crossterm gives up after a
        // moment) is treated as one without support: Ctrl+J still inserts a newline there.
        if !supports_keyboard_enhancement().unwrap_or(false) {
            return Ok(None);
        }

        let flags = KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES;
        execute!(stdout(), PushKeyboardEnhancementFlags(flags))?;
        Ok(Some(Self))
    }
}

impl Drop for KeyboardEnhancement {
    #[expect(
        clippy::let_underscore_must_use,
        reason = "best-effort cleanup on the way out; there is nothing to do if it fails"
    )]
    fn drop(&mut self) {
        let _ = execute!(stdout(), PopKeyboardEnhancementFlags);
    }
}
