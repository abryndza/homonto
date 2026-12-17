use homonto::provider::Usage;
use ratatui::{buffer::Buffer, layout::Rect, style::Stylize, text::Line, widgets::Widget};

/// The tokens of the conversation, under the chat input. Empty until the first response.
#[derive(Default)]
pub(crate) struct StatusLine {
    tokens: Option<Tokens>,
}

struct Tokens {
    /// What the last request sent: the whole conversation.
    context: u64,
    /// Everything sent and received since the start.
    session: u64,
}

impl StatusLine {
    pub(crate) fn add(&mut self, usage: &Usage) {
        let session = self.tokens.as_ref().map_or(0, |tokens| tokens.session);
        self.tokens = Some(Tokens {
            context: usage.input_tokens,
            session: session + usage.input_tokens + usage.output_tokens,
        });
    }
}

impl Widget for &StatusLine {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if let Some(Tokens { context, session }) = &self.tokens {
            Line::from(vec![
                "context ".into(),
                grouped(*context).cyan(),
                " · session ".into(),
                grouped(*session).magenta(),
                " tokens".into(),
            ])
            .dark_gray()
            .render(area, buf);
        }
    }
}

/// The digits in groups of three, split by spaces: 1234567 becomes "1 234 567".
fn grouped(number: u64) -> String {
    let digits = number.to_string();
    let mut grouped = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(' ');
        }
        grouped.push(digit);
    }
    grouped
}

#[cfg(test)]
mod tests {
    use ratatui::style::Color;

    use super::*;
    use crate::test_support::{render_to_buffer, render_to_text};

    #[test]
    fn large_numbers_are_split_into_groups_of_three_digits() {
        let mut status_line = StatusLine::default();

        status_line.add(&Usage {
            input_tokens: 1_234_567,
            output_tokens: 1,
            ..Usage::default()
        });

        assert_eq!(
            render_to_text(&status_line, 50, 1).trim_end(),
            "context 1 234 567 · session 1 234 568 tokens"
        );
    }

    #[test]
    fn the_context_is_cyan_the_session_magenta_and_the_words_dark_gray() {
        let mut status_line = StatusLine::default();
        status_line.add(&Usage {
            input_tokens: 999,
            output_tokens: 0,
            ..Usage::default()
        });

        let buf = render_to_buffer(&status_line, Rect::new(0, 0, 50, 1));

        // "context 999 · session 999 tokens"
        let color = |column: u16| buf[(column, 0)].fg;
        assert_eq!(color(0), Color::DarkGray);
        assert_eq!(color(8), Color::Cyan);
        assert_eq!(color(12), Color::DarkGray);
        assert_eq!(color(22), Color::Magenta);
        assert_eq!(color(26), Color::DarkGray);
    }

    #[test]
    fn small_numbers_stay_whole() {
        let mut status_line = StatusLine::default();

        status_line.add(&Usage {
            input_tokens: 999,
            output_tokens: 0,
            ..Usage::default()
        });

        assert_eq!(
            render_to_text(&status_line, 50, 1).trim_end(),
            "context 999 · session 999 tokens"
        );
    }
}
