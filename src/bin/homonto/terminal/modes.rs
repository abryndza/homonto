//! Terminal modes: what the app turns on when it starts and off when it ends.

use std::io::{self, stdout};

use crossterm::{
    event::{
        DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture,
        KeyboardEnhancementFlags, PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags,
    },
    execute,
    terminal::supports_keyboard_enhancement,
};

/// Every mode the app needs. Dropping it turns them off and leaves the full screen.
pub(super) struct Modes {
    // Fields drop in this order. The full screen goes last, because some terminals keep
    // separate keyboard modes for it and for the shell screen.
    _mouse_capture: MouseCapture,
    _bracketed_paste: BracketedPaste,
    _keyboard_enhancement: Option<KeyboardEnhancement>,
    _full_screen: FullScreen,
}

impl Modes {
    /// Call it after `ratatui::init`, which turns the full screen on. If a mode fails to turn
    /// on, the ones before it are turned off again.
    pub(super) fn enable() -> io::Result<Self> {
        let full_screen = FullScreen;
        let keyboard_enhancement = KeyboardEnhancement::enable()?;
        let bracketed_paste = BracketedPaste::enable()?;
        let mouse_capture = MouseCapture::enable()?;

        Ok(Self {
            _mouse_capture: mouse_capture,
            _bracketed_paste: bracketed_paste,
            _keyboard_enhancement: keyboard_enhancement,
            _full_screen: full_screen,
        })
    }
}

/// Undoes `ratatui::init` when dropped.
struct FullScreen;

impl Drop for FullScreen {
    fn drop(&mut self) {
        ratatui::restore();
    }
}

/// Lets the terminal report Shift+Enter apart from Enter. Dropping it turns that off again.
struct KeyboardEnhancement;

impl KeyboardEnhancement {
    /// `None` if the terminal doesn't support it; then Shift+Enter arrives as Enter.
    /// Blocks while it asks the terminal, so call it before the event loop reads events.
    fn enable() -> io::Result<Option<Self>> {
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
struct BracketedPaste;

impl BracketedPaste {
    fn enable() -> io::Result<Self> {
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

/// Makes the terminal report mouse clicks and the wheel, so the banner horse can react and
/// the timeline can scroll. Most terminals then select text only with Shift held. Dropping
/// it turns that off again.
struct MouseCapture;

impl MouseCapture {
    fn enable() -> io::Result<Self> {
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
