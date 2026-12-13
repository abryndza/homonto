use crate::{banner::Banner, history::content::Content};

/// The banner, then the messages.
pub(crate) struct History {
    pub(super) banner: Banner,
    pub(super) entries: Vec<Content>,
    /// The index of the answer that is still streaming. A message sent during the turn goes
    /// below it, so it need not be the last entry.
    pub(super) streamed_answer: Option<usize>,
}

impl Default for History {
    fn default() -> Self {
        Self {
            banner: Banner::default(),
            entries: vec![Content::Banner, Content::NoMessages],
            streamed_answer: None,
        }
    }
}

impl History {
    pub(crate) fn push_user_message(&mut self, text: String) {
        if matches!(self.entries.last(), Some(Content::NoMessages)) {
            self.entries.pop();
        }
        self.entries.push(Content::UserMessage(text));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        history::test_support::{render, rows},
        test_support::render_to_text,
    };

    #[test]
    fn the_hint_goes_away_with_the_first_message() {
        let mut history = History::default();

        history.push_user_message("Hello".to_owned());

        assert!(!render(&history, 12).contains("No messages yet"));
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
    fn a_message_after_the_first_frame_shows_below_the_banner() {
        let mut history = History::default();
        render_to_text(&history, 60, 12);

        history.push_user_message("Hello".to_owned());

        let screen = render_to_text(&history, 60, 12);
        let banner = screen.find("homonto v").expect("no banner");
        let message = screen.find("› Hello").expect("no message");
        assert!(banner < message);
    }

    #[test]
    fn a_new_width_lays_the_history_out_again() {
        let mut history = History::default();
        history.push_user_message("one two three four".to_owned());
        render_to_text(&history, 30, 4);

        let screen = render_to_text(&history, 10, 4);

        assert_eq!(rows(&screen, 10), ["", "› one two", "three four", ""]);
    }
}
