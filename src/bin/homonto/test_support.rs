use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    buffer::{Buffer, Cell},
    layout::Rect,
    widgets::Widget,
};

pub(crate) fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

pub(crate) fn ctrl(character: char) -> KeyEvent {
    KeyEvent::new(KeyCode::Char(character), KeyModifiers::CONTROL)
}

pub(crate) fn shift(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::SHIFT)
}

pub(crate) fn type_text(mut handle_key: impl FnMut(KeyEvent), text: &str) {
    for character in text.chars() {
        handle_key(key(KeyCode::Char(character)));
    }
}

/// The screen as text, row after row, with no line breaks.
pub(crate) fn render_to_text(widget: impl Widget, width: u16, height: u16) -> String {
    let buf = render_to_buffer(widget, Rect::new(0, 0, width, height));
    buf.content().iter().map(Cell::symbol).collect()
}

/// The screen with colors, for changes that text alone doesn't show.
pub(crate) fn render_to_buffer(widget: impl Widget, area: Rect) -> Buffer {
    let mut buf = Buffer::empty(area);
    widget.render(area, &mut buf);
    buf
}
