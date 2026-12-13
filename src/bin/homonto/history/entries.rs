use crate::{banner::Banner, history::content::Content};

/// The banner, then the messages, then the queued messages. Each entry remembers how many
/// lines it wraps to, so a frame wraps only the entries in view.
pub(crate) struct History {
    pub(super) banner: Banner,
    pub(super) entries: Vec<Entry>,
    /// The sum of every entry's `line_count`, so a frame need not add them up.
    pub(super) rows: usize,
    /// Sent during a turn, not in the conversation yet. They stay below the entries, also
    /// below a streamed answer that grows.
    pub(super) queued: Vec<String>,
    /// The rows `queued` wraps to at `width`.
    pub(super) queued_rows: usize,
    /// The index of the answer that is still streaming. A message sent during the turn goes
    /// below it, so it need not be the last entry.
    pub(super) streamed_answer: Option<usize>,
    /// The width every entry's `line_count` is for.
    pub(super) width: u16,
    /// The height of the last frame: one page of scrolling.
    pub(super) height: u16,
    /// The first row of the window. `None` while the view is at the bottom: it then follows
    /// the newest line.
    pub(super) scrolled_top: Option<usize>,
}

pub(super) struct Entry {
    pub(super) content: Content,
    /// The row the entry starts at: the sum of the `line_count`s above it, so a frame can
    /// find the entry in view by binary search.
    pub(super) start: usize,
    pub(super) line_count: usize,
}

impl Default for History {
    fn default() -> Self {
        let mut history = Self {
            banner: Banner::default(),
            entries: Vec::new(),
            rows: 0,
            queued: Vec::new(),
            queued_rows: 0,
            streamed_answer: None,
            width: 0,
            height: 0,
            scrolled_top: None,
        };
        history.push(Content::Banner);
        history.push(Content::NoMessages);
        history
    }
}

impl History {
    pub(super) fn push_user_message(&mut self, text: String) {
        self.drop_no_messages();
        self.push(Content::UserMessage(text));
    }

    pub(super) fn drop_no_messages(&mut self) {
        if let Some(Entry {
            content: Content::NoMessages,
            ..
        }) = self.entries.last()
        {
            self.pop();
        }
    }

    pub(super) fn push(&mut self, content: Content) {
        let line_count = content.line_count(&self.banner, self.width);
        self.entries.push(Entry {
            content,
            start: self.rows,
            line_count,
        });
        self.rows += line_count;
    }

    fn pop(&mut self) {
        if let Some(entry) = self.entries.pop() {
            self.rows -= entry.line_count;
        }
    }

    /// A new width wraps every entry once; the frames after it reuse the counts.
    pub(super) fn wrap_to(&mut self, width: u16) {
        if width == self.width {
            return;
        }

        self.width = width;
        self.rows = 0;
        for entry in &mut self.entries {
            entry.start = self.rows;
            entry.line_count = entry.content.line_count(&self.banner, width);
            self.rows += entry.line_count;
        }
        self.count_queued_lines();
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::{
        history::test_support::{history_with_messages, render, wrapped_entries_during},
        test_support::{render_to_text, rows},
    };

    #[test]
    fn the_hint_goes_away_with_the_first_message() {
        let mut history = History::default();

        history.push_user_message("Hello".to_owned());

        assert!(!render(&mut history, 12).contains("No messages yet"));
    }

    #[test]
    fn starts_with_the_banner() {
        let mut history = History::default();
        history.push_user_message("Hello".to_owned());

        let screen = render_to_text(&mut history, 60, 12);

        let banner = screen.find("homonto v").expect("no banner");
        let message = screen.find("› Hello").expect("no message");
        assert!(banner < message);
    }

    #[test]
    fn shows_user_messages_in_order() {
        let mut history = History::default();
        history.push_user_message("first".to_owned());
        history.push_user_message("second".to_owned());

        let screen = render(&mut history, 10);

        let first = screen.find("› first").expect("no first message");
        let second = screen.find("› second").expect("no second message");
        assert!(first < second);
    }

    #[test]
    fn a_new_message_wraps_no_entry_out_of_view() {
        let mut history = history_with_messages(20);
        render(&mut history, 4);

        let wrapped = wrapped_entries_during(|| {
            history.push_user_message("new".to_owned());
            render(&mut history, 4);
        });

        assert_eq!(
            wrapped,
            BTreeSet::from(["› message 19", "› new"].map(String::from))
        );
    }

    #[test]
    fn a_message_after_the_first_frame_shows_below_the_banner() {
        let mut history = History::default();
        render_to_text(&mut history, 60, 12);

        history.push_user_message("Hello".to_owned());

        let screen = render_to_text(&mut history, 60, 12);
        let banner = screen.find("homonto v").expect("no banner");
        let message = screen.find("› Hello").expect("no message");
        assert!(banner < message);
    }

    #[test]
    fn a_new_width_lays_the_history_out_again() {
        let mut history = History::default();
        history.push_user_message("one two three four".to_owned());
        render_to_text(&mut history, 30, 4);

        let screen = render_to_text(&mut history, 10, 4);

        assert_eq!(rows(&screen, 10), ["", "› one two", "three four", ""]);
    }
}
