mod chat_input;
mod status_line;
mod timeline;

pub(crate) use chat_input::ChatInput;
pub(crate) use status_line::StatusLine;
pub(crate) use timeline::Timeline;

/// Empty columns between the chat's content and each side of the screen. The chat input's
/// borders still run from edge to edge.
pub(crate) const SIDE_PADDING: u16 = 1;
