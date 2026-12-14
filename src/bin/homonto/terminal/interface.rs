use std::io;

use crossterm::{
    clipboard::CopyToClipboard,
    event::{EventStream, KeyEvent},
    execute,
};
use futures_util::StreamExt;
use ratatui::{
    DefaultTerminal,
    layout::{Position, Rect},
    widgets::Widget,
};

use crate::terminal::{keymap, modes::Modes};

/// What the user did in the terminal.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Input {
    /// Ctrl+C: copies the selection if there is one, otherwise quits.
    Interrupt,
    /// Enter.
    Submit,
    /// Escape: cancels the current response.
    Cancel,
    /// Shift+Enter, or Ctrl+J in terminals that send Shift+Enter as Enter.
    InsertNewline,
    /// A key that is no shortcut, so it edits the text in the chat input.
    Key(KeyEvent),
    Paste(String),
    /// The cell a left click landed on.
    Click(Position),
    Scroll(Scroll),
    Resize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Scroll {
    PageUp,
    PageDown,
    WheelUp,
    WheelDown,
}

/// The terminal in full-screen mode. Dropping it brings back the user's shell screen.
pub(crate) struct Terminal {
    // Fields drop in this order: reading stops before the modes are turned off.
    events: EventStream,
    _modes: Modes,
    screen: DefaultTerminal,
}

impl Terminal {
    /// Blocks for a moment while it asks the terminal what it supports.
    pub(crate) fn open() -> io::Result<Self> {
        let screen = ratatui::init();
        let modes = Modes::enable()?;

        Ok(Self {
            events: EventStream::new(),
            _modes: modes,
            screen,
        })
    }

    /// Waits for the next input and skips events that mean nothing to the app. `None` if the
    /// terminal has no more events. Dropping the future loses no input.
    pub(crate) async fn next_input(&mut self) -> Option<io::Result<Input>> {
        while let Some(event) = self.events.next().await {
            let input = event.map(keymap::input).transpose();
            if input.is_some() {
                return input;
            }
        }
        None
    }

    /// Draws the widget on the whole screen and returns the area it took.
    pub(crate) fn draw(&mut self, widget: impl Widget) -> io::Result<Rect> {
        let frame = self
            .screen
            .draw(|frame| frame.render_widget(widget, frame.area()))?;
        Ok(frame.area)
    }

    /// Uses OSC 52: the terminal puts the text on the system clipboard, also over SSH.
    pub(crate) fn copy_to_clipboard(&mut self, text: &str) -> io::Result<()> {
        execute!(
            self.screen.backend_mut(),
            CopyToClipboard::to_clipboard_from(text)
        )
    }
}
