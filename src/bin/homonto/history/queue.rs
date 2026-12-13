use ratatui::{style::Stylize, text::Line};

use crate::history::{
    content::{message_lines, prefixed_lines},
    entries::History,
};

impl History {
    pub(crate) fn push_queued_message(&mut self, text: String) {
        self.drop_no_messages();
        self.queued.push(text);
    }

    /// The messages joined the conversation in the order they were queued: they leave the
    /// front of the queue and show as user messages.
    pub(crate) fn push_sent_messages(&mut self, messages: Vec<String>) {
        self.queued.drain(..messages.len().min(self.queued.len()));
        for text in messages {
            self.push_user_message(text);
        }
    }
}

/// Each message dimmed like a user message, then a hint under the last one.
pub(super) fn push_queued_lines<'a>(messages: &'a [String], lines: &mut Vec<Line<'a>>) {
    let Some((last, others)) = messages.split_last() else {
        return;
    };

    for message in others {
        lines.extend(message_lines(message).map(Line::dark_gray));
    }
    lines.extend(prefixed_lines(last).map(Line::dark_gray));
    lines.push(Line::from(
        "  queued · Esc to interrupt and send now".dark_gray(),
    ));
    lines.push(Line::default());
}

#[cfg(test)]
use crate::history::test_support::record_wrapped_entry;
use crate::history::{
    content::{WRAP, message_lines, prefixed_lines},
    entries::History,
};

impl History {
    pub(crate) fn push_queued_message(&mut self, text: String) {
        self.drop_no_messages();
        self.queued.push(text);
        self.count_queued_lines();
    }

    /// The messages joined the conversation in the order they were queued: they leave the
    /// front of the queue and show as user messages.
    pub(crate) fn push_sent_messages(&mut self, messages: Vec<String>) {
        self.queued.drain(..messages.len().min(self.queued.len()));
        self.count_queued_lines();

        for text in messages {
            self.push_user_message(text);
        }
    }

    pub(super) fn count_queued_lines(&mut self) {
        let mut lines = Vec::new();
        push_queued_lines(&self.queued, &mut lines);
        self.queued_rows = Paragraph::new(lines).wrap(WRAP).line_count(self.width);
    }
}

/// Each message dimmed like a user message, then a hint under the last one.
pub(super) fn push_queued_lines<'a>(messages: &'a [String], lines: &mut Vec<Line<'a>>) {
    let Some((last, others)) = messages.split_last() else {
        return;
    };
    #[cfg(test)]
    let first_line = lines.len();

    for message in others {
        lines.extend(message_lines(message).map(Line::dark_gray));
    }
    lines.extend(prefixed_lines(last).map(Line::dark_gray));
    lines.push(Line::from(
        "  queued · Esc to interrupt and send now".dark_gray(),
    ));
    lines.push(Line::default());

    #[cfg(test)]
    record_wrapped_entry(lines.get(first_line));
}

#[cfg(test)]
mod tests {
    use ratatui::{layout::Rect, style::Color};

    use super::*;
    use crate::test_support::{render_to_buffer, render_to_text, rows};

    #[test]
    fn a_queued_message_shows_dimmed_with_a_hint_below() {
        let mut history = History::default();
        history.push_user_message("Hi".to_owned());
        render_to_text(&mut history, 50, 4);

        history.push_queued_message("Again".to_owned());

        let screen = render_to_text(&mut history, 50, 4);
        assert_eq!(
            rows(&screen, 50),
            [
                "",
                "› Again",
                "  queued · Esc to interrupt and send now",
                ""
            ]
        );
        let buffer = render_to_buffer(&mut history, Rect::new(0, 0, 50, 4));
        assert_eq!(buffer[(2, 1)].fg, Color::DarkGray);
    }

    #[test]
    fn two_queued_messages_share_one_hint_under_the_last() {
        let mut history = History::default();

        history.push_queued_message("First".to_owned());
        history.push_queued_message("Second".to_owned());

        let screen = render_to_text(&mut history, 50, 5);
        assert_eq!(
            rows(&screen, 50),
            [
                "› First",
                "",
                "› Second",
                "  queued · Esc to interrupt and send now",
                ""
            ]
        );
    }

    #[test]
    fn shows_the_end_of_a_queue_taller_than_the_screen() {
        let mut history = History::default();
        history.push_user_message("Hi".to_owned());

        history.push_queued_message("First".to_owned());
        history.push_queued_message("Second".to_owned());

        let screen = render_to_text(&mut history, 50, 2);
        assert_eq!(
            rows(&screen, 50),
            ["  queued · Esc to interrupt and send now", ""]
        );
    }

    #[test]
    fn queued_messages_stay_below_a_growing_answer() {
        let mut history = History::default();
        history.push_answer_chunk("Hel".to_owned());

        history.push_queued_message("Again".to_owned());
        history.push_answer_chunk("lo".to_owned());

        let screen = render_to_text(&mut history, 50, 5);
        assert_eq!(
            rows(&screen, 50),
            [
                "Hello",
                "",
                "› Again",
                "  queued · Esc to interrupt and send now",
                ""
            ]
        );
    }

    #[test]
    fn sent_messages_leave_the_queue_as_user_messages() {
        let mut history = History::default();
        history.push_queued_message("First".to_owned());
        history.push_queued_message("Second".to_owned());
        render_to_text(&mut history, 50, 5);

        history.push_sent_messages(vec!["First".to_owned()]);

        let screen = render_to_text(&mut history, 50, 5);
        assert_eq!(
            rows(&screen, 50),
            [
                "› First",
                "",
                "› Second",
                "  queued · Esc to interrupt and send now",
                ""
            ]
        );
        let buffer = render_to_buffer(&mut history, Rect::new(0, 0, 50, 5));
        assert_eq!(buffer[(2, 0)].fg, Color::Reset);
        assert_eq!(buffer[(2, 2)].fg, Color::DarkGray);
    }
}
