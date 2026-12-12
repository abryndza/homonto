use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::Stylize,
    text::Line,
    widgets::{Paragraph, Widget, Wrap},
};

use crate::banner;

#[derive(Default)]
pub(crate) struct History {
    user_messages: Vec<String>,
}

impl History {
    pub(crate) fn push_user_message(&mut self, text: String) {
        self.user_messages.push(text);
    }
}

impl Widget for &History {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let mut lines: Vec<Line> = banner::lines();
        lines.push(Line::default());
        if self.user_messages.is_empty() {
            lines.push(Line::from("No messages yet".dark_gray()));
        } else {
            lines.extend(
                self.user_messages
                    .iter()
                    .flat_map(|message| message_lines(message)),
            );
        }
        let paragraph = Paragraph::new(lines).wrap(Wrap { trim: false });

        // Lays out the whole history on every draw. Fine while it holds only user messages;
        // streamed answers will need the cache from the history design.
        let overflow = paragraph
            .line_count(area.width)
            .saturating_sub(usize::from(area.height));
        let top = u16::try_from(overflow).unwrap_or(u16::MAX);
        paragraph.scroll((top, 0)).render(area, buf);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::render_to_text;

    #[test]
    fn shows_a_hint_when_empty() {
        assert!(render(&History::default(), 3).contains("No messages yet"));
    }

    #[test]
    fn starts_with_the_banner() {
        let mut history = History::default();
        history.push_user_message("Hello".to_owned());

        let screen = render_to_text(&history, 60, 12);

        let banner = screen.find("homonto v").expect("no banner");
        let message = screen.find("› Hello").expect("no message");
        assert!(banner < message);
    }

    #[test]
    fn shows_user_messages_in_order() {
        let mut history = History::default();
        history.push_user_message("first".to_owned());
        history.push_user_message("second".to_owned());

        let screen = render(&history, 10);

        let first = screen.find("› first").expect("no first message");
        let second = screen.find("› second").expect("no second message");
        assert!(first < second);
    }

    #[test]
    fn keeps_the_newest_message_in_view() {
        let mut history = History::default();
        for number in 0..10 {
            history.push_user_message(format!("message {number}"));
        }

        let screen = render(&history, 3);

        assert!(screen.contains("message 9"));
        assert!(!screen.contains("message 0"));
    }

    fn render(history: &History, height: u16) -> String {
        render_to_text(history, 30, height)
    }
}
