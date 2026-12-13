use ratatui::{style::Stylize, text::Line};

use crate::banner::Banner;

pub(super) enum Content {
    Banner,
    /// Stands where the messages go until the first one arrives.
    NoMessages,
    UserMessage(String),
    Answer(String),
    /// Where a cancelled turn stopped. It stands for the note the model gets.
    Cancelled,
    Error(String),
}

impl Content {
    pub(super) fn lines(&self, banner: &Banner) -> Vec<Line<'_>> {
        match self {
            Self::Banner => {
                let mut lines = banner.lines();
                lines.push(Line::default());
                lines
            }
            Self::NoMessages => vec![Line::from("No messages yet".dark_gray())],
            Self::UserMessage(text) => message_lines(text).collect(),
            Self::Answer(text) => answer_lines(text).collect(),
            Self::Cancelled => cancelled_lines(),
            Self::Error(message) => error_lines(message).collect(),
        }
    }
}

/// The message, then a blank line to set it apart.
pub(super) fn message_lines(message: &str) -> impl Iterator<Item = Line<'_>> {
    prefixed_lines(message).chain([Line::default()])
}

/// The message with a `›` before its first line.
pub(super) fn prefixed_lines(message: &str) -> impl Iterator<Item = Line<'_>> {
    message.lines().enumerate().map(|(index, line)| {
        let prefix = if index == 0 { "› " } else { "  " };
        Line::from(vec![prefix.dark_gray(), line.into()])
    })
}

/// Plain text, then a blank line to set it apart.
fn answer_lines(answer: &str) -> impl Iterator<Item = Line<'_>> {
    answer.lines().map(Line::from).chain([Line::default()])
}

/// Dimmed, then a blank line to set it apart.
fn cancelled_lines() -> Vec<Line<'static>> {
    vec![Line::from("⏹ Interrupted".dark_gray()), Line::default()]
}

/// In red, then a blank line to set it apart.
fn error_lines(message: &str) -> impl Iterator<Item = Line<'_>> {
    message
        .lines()
        .map(|line| Line::from(line.red()))
        .chain([Line::default()])
}

#[cfg(test)]
mod tests {
    use crate::history::{History, test_support::render};

    #[test]
    fn shows_a_hint_when_empty() {
        assert!(render(&mut History::default(), 3).contains("No messages yet"));
    }
}
