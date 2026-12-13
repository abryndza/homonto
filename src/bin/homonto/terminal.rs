//! Terminal setup beyond what `ratatui::init` does.

use std::io::{self, stdout};

use crossterm::{
    cursor::{Hide, Show},
    event::{
        DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture,
        KeyboardEnhancementFlags, PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags,
    },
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

/// Makes the terminal deliver a paste as one event. Without it a pasted newline arrives as
/// Enter and sends the message halfway through. Dropping it turns that off again.
pub(crate) struct BracketedPaste;

impl BracketedPaste {
    pub(crate) fn enable() -> io::Result<Self> {
        execute!(stdout(), EnableBracketedPaste)?;
        Ok(Self)
    }
}

impl Drop for BracketedPaste {
    #[expect(
        clippy::let_underscore_must_use,
        reason = "best-effort cleanup on the way out; there is nothing to do if it fails"
    )]
    fn drop(&mut self) {
        let _ = execute!(stdout(), DisableBracketedPaste);
    }
}

/// Makes the terminal report mouse clicks and the wheel, so the banner horse can react to clicks
/// and the wheel can scroll the history. Most terminals then select text only with Shift held.
/// Dropping it turns that off again.
pub(crate) struct MouseCapture;

impl MouseCapture {
    pub(crate) fn enable() -> io::Result<Self> {
        execute!(stdout(), EnableMouseCapture)?;
        Ok(Self)
    }
}

impl Drop for MouseCapture {
    #[expect(
        clippy::let_underscore_must_use,
        reason = "best-effort cleanup on the way out; there is nothing to do if it fails"
    )]
    fn drop(&mut self) {
        let _ = execute!(stdout(), DisableMouseCapture);
    }
}

/// Dropping it shows the cursor again. Ratatui hides the cursor for every frame, but the frames
/// are drawn into memory, so what it writes to undo that never reaches the terminal.
pub(crate) struct HiddenCursor;

impl HiddenCursor {
    pub(crate) fn enable() -> io::Result<Self> {
        execute!(stdout(), Hide)?;
        Ok(Self)
    }
}

impl Drop for HiddenCursor {
    #[expect(
        clippy::let_underscore_must_use,
        reason = "best-effort cleanup on the way out; there is nothing to do if it fails"
    )]
    fn drop(&mut self) {
        let _ = execute!(stdout(), Show);
    }
}
