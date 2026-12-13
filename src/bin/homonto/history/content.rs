use ratatui::{
    style::Stylize,
    text::Line,
    widgets::{Paragraph, Wrap},
};

#[cfg(test)]
use crate::history::test_support::record_wrapped_entry;
use crate::{banner::Banner, history::queue::push_queued_lines};

pub(super) const WRAP: Wrap = Wrap { trim: false };

pub(super) enum Content {
    Banner,
    /// Stands where the messages go until the first one arrives.
    NoMessages,
    UserMessage(String),
    /// Sent during a turn, not in the conversation yet.
    QueuedMessages(Vec<String>),
    Answer(String),
    /// Where a cancelled turn stopped. It stands for the note the model gets.
    Cancelled,
    Error(String),
}

impl Content {
    pub(super) fn line_count(&self, banner: &Banner, width: u16) -> usize {
        let mut lines = Vec::new();
        push_entry_lines(self.lines(banner), &mut lines);
        Paragraph::new(lines).wrap(WRAP).line_count(width)
    }

    /// The lines from either end, so a frame can take only the end of the first entry in view.
    pub(super) fn lines(
        &self,
        banner: &Banner,
    ) -> Box<dyn DoubleEndedIterator<Item = Line<'_>> + '_> {
        match self {
            Self::Banner => Box::new(banner.lines().into_iter().chain([Line::default()])),
            Self::NoMessages => Box::new([Line::from("No messages yet".dark_gray())].into_iter()),
            Self::UserMessage(text) => Box::new(message_lines(text)),
            Self::QueuedMessages(messages) => {
                let mut lines = Vec::new();
                push_queued_lines(messages, &mut lines);
                Box::new(lines.into_iter())
            }
            Self::Answer(text) => Box::new(answer_lines(text)),
            Self::Cancelled => Box::new(cancelled_lines().into_iter()),
            Self::Error(message) => Box::new(error_lines(message)),
        }
    }
}

/// Adds the lines of one entry.
pub(super) fn push_entry_lines<'a>(
    entry_lines: impl Iterator<Item = Line<'a>>,
    lines: &mut Vec<Line<'a>>,
) {
    #[cfg(test)]
    let first_line = lines.len();

    lines.extend(entry_lines);

    #[cfg(test)]
    record_wrapped_entry(lines.get(first_line));
}

/// The message, then a blank line to set it apart.
pub(super) fn message_lines(message: &str) -> impl DoubleEndedIterator<Item = Line<'_>> {
    prefixed_lines(message).chain([Line::default()])
}

/// The message with a `›` before its first line.
pub(super) fn prefixed_lines(message: &str) -> impl DoubleEndedIterator<Item = Line<'_>> {
    fn prefixed<'a>(prefix: &'static str, line: &'a str) -> Line<'a> {
        Line::from(vec![prefix.dark_gray(), line.into()])
    }

    let mut text = message.lines();
    let first = text.next().map(|line| prefixed("› ", line));
    let rest = text.map(|line| prefixed("  ", line));
    first.into_iter().chain(rest)
}

/// Plain text, then a blank line to set it apart.
fn answer_lines(answer: &str) -> impl DoubleEndedIterator<Item = Line<'_>> {
    answer.lines().map(Line::from).chain([Line::default()])
}

/// Dimmed, then a blank line to set it apart.
fn cancelled_lines() -> [Line<'static>; 2] {
    [Line::from("⏹ Interrupted".dark_gray()), Line::default()]
}

/// In red, then a blank line to set it apart.
fn error_lines(message: &str) -> impl DoubleEndedIterator<Item = Line<'_>> {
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
