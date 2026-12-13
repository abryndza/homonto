use ratatui::{text::Text, widgets::Paragraph};

use crate::history::{
    content::{Content, WRAP},
    entries::{Entry, History},
};

impl History {
    /// Starts an answer, or adds `text` to the one that is streaming. Only the text from the
    /// answer's last line break on is wrapped again: the lines above it keep their rows.
    pub(crate) fn push_answer_chunk(&mut self, text: String) {
        let streamed = self
            .streamed_answer
            .and_then(|index| Some((index, self.entries.get_mut(index)?)));
        let Some((
            index,
            Entry {
                content: Content::Answer(answer),
                line_count,
                ..
            },
        )) = streamed
        else {
            self.streamed_answer = Some(self.entries.len());
            self.push(Content::Answer(text));
            return;
        };

        let last_break = answer.rfind('\n').unwrap_or(0);
        let old_rows = text_rows(answer.split_at(last_break).1, self.width);
        answer.push_str(&text);
        let new_rows = text_rows(answer.split_at(last_break).1, self.width);
        *line_count = *line_count - old_rows + new_rows;
        self.rows = self.rows - old_rows + new_rows;
        // Only the messages sent during the turn lie below the answer.
        for entry in self.entries.iter_mut().skip(index + 1) {
            entry.start = entry.start - old_rows + new_rows;
        }
    }

    /// The streamed answer is complete; the next chunk starts a new one.
    pub(crate) fn end_answer(&mut self) {
        self.streamed_answer = None;
    }

    /// Removes the unfinished text of the streamed answer: it is not in the conversation.
    pub(crate) fn drop_answer(&mut self) {
        if let Some(index) = self.streamed_answer.take() {
            let answer = self.entries.remove(index);
            self.rows -= answer.line_count;
            for entry in self.entries.iter_mut().skip(index) {
                entry.start -= answer.line_count;
            }
        }
    }

    pub(crate) fn push_interrupted(&mut self) {
        self.push(Content::Interrupted);
    }

    pub(crate) fn push_error(&mut self, message: String) {
        self.push(Content::Error(message));
    }
}

/// The rows the lines of `text` wrap to, as part of an answer.
fn text_rows(text: &str, width: u16) -> usize {
    Paragraph::new(text.lines().collect::<Text>())
        .wrap(WRAP)
        .line_count(width)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use ratatui::{layout::Rect, style::Color};

    use super::*;
    use crate::{
        history::test_support::{history_with_messages, render, wrapped_entries_during},
        test_support::{render_to_buffer, render_to_text, rows},
    };

    #[test]
    fn an_answer_grows_below_its_message_without_a_prefix() {
        let mut history = History::default();
        history.push_user_message("Hi".to_owned());

        history.push_answer_chunk("Hel".to_owned());
        history.push_answer_chunk("lo".to_owned());

        let screen = render_to_text(&mut history, 10, 4);
        assert_eq!(rows(&screen, 10), ["› Hi", "", "Hello", ""]);
    }

    #[test]
    fn the_newest_line_of_a_growing_answer_stays_in_view() {
        let mut history = History::default();
        history.push_answer_chunk("one\ntwo".to_owned());
        render_to_text(&mut history, 10, 3);

        history.push_answer_chunk("\nthree\nfour".to_owned());

        let screen = render_to_text(&mut history, 10, 3);
        assert_eq!(rows(&screen, 10), ["three", "four", ""]);
    }

    #[test]
    fn a_growing_answer_wraps_no_entry_out_of_view() {
        let mut history = history_with_messages(20);
        history.push_answer_chunk("Hel".to_owned());
        render(&mut history, 4);

        let wrapped = wrapped_entries_during(|| {
            history.push_answer_chunk("lo".to_owned());
            render(&mut history, 4);
        });

        assert_eq!(
            wrapped,
            BTreeSet::from(["› message 19", "Hello"].map(String::from))
        );
    }

    #[test]
    fn an_answer_streamed_in_pieces_wraps_like_the_whole_answer() {
        let mut history = History::default();
        render_to_text(&mut history, 10, 6);

        for piece in [
            "one two",
            " three four\nfi",
            "ve\n",
            "\nsix seven",
            " eight\n",
            "nine",
        ] {
            history.push_answer_chunk(piece.to_owned());
        }

        let screen = render_to_text(&mut history, 10, 6);
        assert_eq!(
            rows(&screen, 10),
            ["five", "", "six seven", "eight", "nine", ""]
        );
    }

    #[test]
    fn a_short_answer_streamed_in_pieces_leaves_the_horse_in_place() {
        let mut history = History::default();
        let area = Rect::new(0, 2, 60, 12);
        render_to_buffer(&mut history, area);

        for piece in ["Hel", "lo", " there"] {
            history.push_answer_chunk(piece.to_owned());
        }

        assert_eq!(history.horse_area(area), Some(Rect::new(3, 3, 10, 4)));
    }

    #[test]
    fn dropping_a_long_answer_brings_the_horse_back_into_view() {
        let mut history = History::default();
        let area = Rect::new(0, 2, 60, 12);
        render_to_buffer(&mut history, area);
        history.push_answer_chunk("1\n2\n3\n4\n5\n6".to_owned());

        history.drop_answer();

        assert_eq!(history.horse_area(area), Some(Rect::new(3, 3, 10, 4)));
    }

    #[test]
    fn a_message_sent_while_the_answer_streams_goes_below_it() {
        let mut history = History::default();
        history.push_answer_chunk("Hel".to_owned());

        history.push_user_message("Again".to_owned());
        history.push_answer_chunk("lo".to_owned());

        let screen = render_to_text(&mut history, 10, 4);
        assert_eq!(rows(&screen, 10), ["Hello", "", "› Again", ""]);
    }

    #[test]
    fn a_message_sent_while_the_answer_streams_moves_down_as_it_grows() {
        let mut history = History::default();
        render_to_text(&mut history, 10, 2);
        history.push_answer_chunk("one".to_owned());
        history.push_user_message("Again".to_owned());

        history.push_answer_chunk("\ntwo\nthree".to_owned());

        let screen = render_to_text(&mut history, 10, 2);
        assert_eq!(rows(&screen, 10), ["› Again", ""]);
    }

    #[test]
    fn a_message_sent_while_the_answer_streams_moves_up_when_it_is_dropped() {
        let mut history = History::default();
        render_to_text(&mut history, 10, 4);
        history.push_user_message("Hi".to_owned());
        history.push_answer_chunk("one\ntwo\nthree".to_owned());
        history.push_user_message("Again".to_owned());

        history.drop_answer();

        let screen = render_to_text(&mut history, 10, 4);
        assert_eq!(rows(&screen, 10), ["› Hi", "", "› Again", ""]);
    }

    #[test]
    fn a_chunk_after_the_end_of_an_answer_starts_a_new_one() {
        let mut history = History::default();
        history.push_answer_chunk("First".to_owned());

        history.end_answer();
        history.push_answer_chunk("Second".to_owned());

        let screen = render_to_text(&mut history, 10, 4);
        assert_eq!(rows(&screen, 10), ["First", "", "Second", ""]);
    }

    #[test]
    fn dropping_the_answer_keeps_the_message_sent_below_it() {
        let mut history = History::default();
        history.push_user_message("Hi".to_owned());
        history.push_answer_chunk("Unfinished".to_owned());
        history.push_user_message("Again".to_owned());

        history.drop_answer();

        let screen = render_to_text(&mut history, 10, 4);
        assert_eq!(rows(&screen, 10), ["› Hi", "", "› Again", ""]);
    }

    #[test]
    fn an_error_shows_in_red() {
        let mut history = History::default();
        history.push_user_message("Hello".to_owned());

        history.push_error("network error".to_owned());

        let screen = render_to_text(&mut history, 30, 3);
        assert_eq!(rows(&screen, 30), ["", "network error", ""]);
        let buffer = render_to_buffer(&mut history, Rect::new(0, 0, 30, 3));
        assert_eq!(buffer[(0, 1)].fg, Color::Red);
    }
}
