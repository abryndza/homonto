use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use homonto::{
    agent::{Answer, PermissionRequest},
    tool::Preview,
};
use ratatui::{
    buffer::{Buffer, Cell},
    layout::Rect,
    widgets::Widget,
};
use tokio::sync::oneshot::{self, Receiver};

pub(crate) fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

pub(crate) fn ctrl(character: char) -> KeyEvent {
    KeyEvent::new(KeyCode::Char(character), KeyModifiers::CONTROL)
}

pub(crate) fn shift(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::SHIFT)
}

pub(crate) fn left_click(column: u16, row: u16) -> MouseEvent {
    mouse(MouseEventKind::Down(MouseButton::Left), column, row)
}

pub(crate) fn mouse(kind: MouseEventKind, column: u16, row: u16) -> MouseEvent {
    MouseEvent {
        kind,
        column,
        row,
        modifiers: KeyModifiers::NONE,
    }
}

pub(crate) fn type_text(mut handle_key: impl FnMut(KeyEvent), text: &str) {
    for character in text.chars() {
        handle_key(key(KeyCode::Char(character)));
    }
}

/// A request to do `description`, and where its answer arrives.
pub(crate) fn permission_request(
    description: &str,
    preview: Preview,
) -> (PermissionRequest, Receiver<Answer>) {
    let (reply, answer) = oneshot::channel();
    let request = PermissionRequest {
        description: description.to_owned(),
        preview,
        reply,
    };
    (request, answer)
}

/// The screen as text, row after row, with no line breaks.
pub(crate) fn render_to_text(widget: impl Widget, width: u16, height: u16) -> String {
    let buf = render_to_buffer(widget, Rect::new(0, 0, width, height));
    buffer_text(&buf)
}

/// The text of `buf`, row after row, with no line breaks.
pub(crate) fn buffer_text(buf: &Buffer) -> String {
    buf.content().iter().map(Cell::symbol).collect()
}

/// The rows of a screen from `render_to_text`, without the spaces that pad them to `width`.
pub(crate) fn rows(screen: &str, width: usize) -> Vec<String> {
    let characters: Vec<char> = screen.chars().collect();
    characters
        .chunks(width)
        .map(|row| row.iter().collect::<String>().trim_end().to_owned())
        .collect()
}

/// The screen with colors, for changes that text alone doesn't show.
pub(crate) fn render_to_buffer(widget: impl Widget, area: Rect) -> Buffer {
    draw_to_buffer(area, |area, buf| widget.render(area, buf))
}

/// The screen that `draw` makes in `area`, for what draws with more than a `Widget` gets.
pub(crate) fn draw_to_buffer(area: Rect, draw: impl FnOnce(Rect, &mut Buffer)) -> Buffer {
    let mut buf = Buffer::empty(area);
    draw(area, &mut buf);
    buf
}
