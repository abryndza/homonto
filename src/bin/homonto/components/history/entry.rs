use ratatui::{
    style::Stylize,
    text::Line,
    widgets::{Paragraph, Wrap},
};

/// One thing the history shows below the banner.
pub(super) enum Entry {
    UserMessage(String),
    /// Grows while the response streams.
    AssistantMessage(String),
    Error(String),
    Cancelled,
}

impl Entry {
    /// With a blank line after it, to set it apart from the next one.
    pub(super) fn paragraph(&self) -> Paragraph<'_> {
        let mut lines: Vec<Line> = match self {
            Self::UserMessage(text) => user_message_lines(text).collect(),
            Self::AssistantMessage(text) => text.lines().map(Line::from).collect(),
            Self::Error(text) => text.lines().map(|line| Line::from(line.red())).collect(),
            Self::Cancelled => vec![Line::from("Cancelled".dark_gray())],
        };
        // The blank line before the next entry. It counts as one of this entry's rows.
        lines.push(Line::default());
        wrapped(lines)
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
