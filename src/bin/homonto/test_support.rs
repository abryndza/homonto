use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use homonto::agent::{AgentEvent, Command};
use ratatui::{
    buffer::{Buffer, Cell},
    layout::Rect,
    widgets::Widget,
};
use tokio::sync::mpsc::{self, Receiver, UnboundedSender};

use crate::agent_loop_channels::AgentLoopChannels;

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

/// The receiver of the commands and the sender of the events stand in for the agent loop.
#[expect(
    clippy::disallowed_methods,
    reason = "the channel of the real agent loop is unbounded too, and a test sends few events"
)]
pub(crate) fn agent_loop_with_room_for(
    commands: usize,
) -> (
    AgentLoopChannels,
    Receiver<Command>,
    UnboundedSender<AgentEvent>,
) {
    let (command_sender, command_receiver) = mpsc::channel(commands);
    let (event_sender, events) = mpsc::unbounded_channel();
    let agent_loop = AgentLoopChannels::new(command_sender, events);
    (agent_loop, command_receiver, event_sender)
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

/// The screen's rows without the spaces that pad them to `width`.
pub(crate) fn rows(screen: &str, width: usize) -> Vec<String> {
    let characters: Vec<char> = screen.chars().collect();
    characters
        .chunks(width)
        .map(|row| row.iter().collect::<String>().trim_end().to_owned())
        .collect()
}
