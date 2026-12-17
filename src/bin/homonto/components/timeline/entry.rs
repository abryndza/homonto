use ratatui::{
    style::Stylize,
    text::Line,
    widgets::{Paragraph, Wrap},
};

use crate::{components::timeline::tool_call::ToolCall, kit::Clock};

/// One thing the timeline shows below the banner.
pub(super) enum Entry {
    UserMessage(String),
    /// Grows while the response streams.
    AssistantMessage(String),
    ToolCall(ToolCall),
    Error(String),
    Cancelled,
}

impl Entry {
    /// For an area `width` columns wide. With a blank line after it, to set it apart from the next
    /// one. Without a clock what moves stands still, in as many rows.
    pub(super) fn paragraph(&self, width: u16, clock: Option<&mut Clock>) -> Paragraph<'_> {
        Default::default() /* ~ changed by cargo-mutants ~ */
    }
}

/// Wraps between words and keeps the indent of each line.
pub(super) fn wrapped(lines: Vec<Line<'_>>) -> Paragraph<'_> {
    Paragraph::new(lines).wrap(Wrap { trim: false })
}

/// The message with a `›` before its first line.
pub(super) fn user_message_lines(text: &str) -> impl Iterator<Item = Line<'_>> {
    text.lines().enumerate().map(|(index, line)| {
        let prefix = if index == 0 { "› " } else { "  " };
        Line::from(vec![prefix.dark_gray(), line.into()])
    })
}
