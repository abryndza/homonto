use crate::history::{content::Content, entries::History};

impl History {
    /// Starts an answer, or adds `text` to the one that is streaming.
    pub(crate) fn push_answer_chunk(&mut self, text: String) {
        let streamed = self
            .streamed_answer
            .and_then(|index| self.entries.get_mut(index));
        let Some(entry) = streamed else {
            self.streamed_answer = Some(self.entries.len());
            self.push(Content::Answer(text));
            return;
        };

        if let Content::Answer(answer) = &mut entry.content {
            answer.push_str(&text);
        }
        let line_count = entry.content.line_count(&self.banner, self.width);
        self.rows = self.rows - entry.line_count + line_count;
        entry.line_count = line_count;
    }

    /// The streamed answer is complete; the next chunk starts a new one.
    pub(crate) fn end_answer(&mut self) {
        self.streamed_answer = None;
    }

    /// Removes the unfinished text of the streamed answer: it is not in the conversation.
    pub(crate) fn drop_answer(&mut self) {
        if let Some(index) = self.streamed_answer.take() {
            self.entries.remove(index);
        }
    }

    pub(crate) fn push_error(&mut self, message: String) {
        self.push(Content::Error(message));
    }
}

#[cfg(test)]
mod tests {
    use ratatui::{layout::Rect, style::Color};

    use super::*;
    use crate::{
        history::test_support::rows,
        test_support::{render_to_buffer, render_to_text},
    };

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
