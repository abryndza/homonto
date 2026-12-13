use ratatui::{style::Stylize, text::Line};

use crate::banner::Banner;

pub(super) enum Content {
    Banner,
    /// Stands where the messages go until the first one arrives.
    NoMessages,
    UserMessage(String),
    Answer(String),
    /// Where a cancelled turn stopped. It stands for the note the model gets.
    Interrupted,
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
            Self::Interrupted => interrupted_lines().into(),
            Self::Error(message) => error_lines(message).collect(),
        }
    }
}

/// The message with a `›` before its first line, then a blank line to set it apart.
fn message_lines(message: &str) -> impl Iterator<Item = Line<'_>> {
    let text = message.lines().enumerate().map(|(index, line)| {
        let prefix = if index == 0 { "› " } else { "  " };
        Line::from(vec![prefix.dark_gray(), line.into()])
    });
    text.chain([Line::default()])
}

/// Plain text, then a blank line to set it apart.
fn answer_lines(answer: &str) -> impl Iterator<Item = Line<'_>> {
    answer.lines().map(Line::from).chain([Line::default()])
}

/// Dimmed, then a blank line to set it apart.
fn interrupted_lines() -> [Line<'static>; 2] {
    [Line::from("⏹ Interrupted".dark_gray()), Line::default()]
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
