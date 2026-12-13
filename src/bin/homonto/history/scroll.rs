use crate::history::entries::History;

impl History {
    pub(crate) fn scroll_page_up(&mut self) {
        self.scroll_up(usize::from(self.height));
    }

    pub(crate) fn scroll_up(&mut self, rows: usize) {
        let top = self.window_top(self.height);
        self.scroll_to(top.saturating_sub(rows));
    }

    pub(crate) fn scroll_page_down(&mut self) {
        self.scroll_down(usize::from(self.height));
    }

    pub(crate) fn scroll_down(&mut self, rows: usize) {
        let top = self.window_top(self.height);
        self.scroll_to(top + rows);
    }

    /// A top at the newest window or below it puts the view back at the bottom.
    fn scroll_to(&mut self, top: usize) {
        let newest = self.newest_window_top(self.height);
        self.scrolled_top = (top < newest).then_some(top);
    }

    /// The first row of the window `height` rows high that is in view.
    pub(super) fn window_top(&self, height: u16) -> usize {
        let newest = self.newest_window_top(height);
        self.scrolled_top.map_or(newest, |top| top.min(newest))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use ratatui::layout::Rect;

    use super::*;
    use crate::{
        history::test_support::{history_with_messages, render, wrapped_entries_during},
        test_support::{render_to_buffer, render_to_text, rows},
    };

    #[test]
    fn the_horse_comes_back_when_the_history_scrolls_to_the_top() {
        let mut history = history_with_messages(10);
        let area = Rect::new(0, 0, 60, 6);
        render_to_buffer(&mut history, area);

        for _ in 0..10 {
            history.scroll_page_up();
        }

        assert_eq!(history.horse_area(area), Some(Rect::new(3, 1, 10, 4)));
    }

    #[test]
    fn page_up_shows_the_lines_a_screen_above() {
        let mut history = history_with_messages(10);
        render(&mut history, 4);

        history.scroll_page_up();

        let screen = render_to_text(&mut history, 30, 4);
        assert_eq!(rows(&screen, 30), ["› message 6", "", "› message 7", ""]);
    }

    #[test]
    fn a_view_scrolled_up_wraps_no_entry_below_it() {
        let mut history = history_with_messages(20);
        render(&mut history, 4);
        history.scroll_page_up();

        let wrapped = wrapped_entries_during(|| {
            render(&mut history, 4);
        });

        assert_eq!(
            wrapped,
            BTreeSet::from(["› message 16", "› message 17"].map(String::from))
        );
    }

    #[test]
    fn page_down_shows_the_lines_a_screen_below() {
        let mut history = history_with_messages(10);
        render(&mut history, 4);
        history.scroll_page_up();
        history.scroll_page_up();

        history.scroll_page_down();

        let screen = render_to_text(&mut history, 30, 4);
        assert_eq!(rows(&screen, 30), ["› message 6", "", "› message 7", ""]);
    }

    #[test]
    fn page_up_moves_no_further_than_the_top_of_the_history() {
        let mut history = history_with_messages(5);
        render(&mut history, 7);
        for _ in 0..10 {
            history.scroll_page_up();
        }

        history.scroll_page_down();

        // The banner and the blank line below it fill the first seven rows.
        let screen = render_to_text(&mut history, 30, 7);
        assert_eq!(
            rows(&screen, 30),
            [
                "› message 0",
                "",
                "› message 1",
                "",
                "› message 2",
                "",
                "› message 3"
            ]
        );
    }

    #[test]
    fn page_down_does_not_scroll_past_the_newest_line() {
        let mut history = history_with_messages(10);
        render(&mut history, 4);
        history.scroll_page_up();

        history.scroll_page_down();
        history.scroll_page_down();

        let screen = render_to_text(&mut history, 30, 4);
        assert_eq!(rows(&screen, 30), ["› message 8", "", "› message 9", ""]);
    }

    #[test]
    fn a_growing_answer_does_not_move_a_view_scrolled_up() {
        let mut history = history_with_messages(10);
        history.push_answer_chunk("one".to_owned());
        render(&mut history, 4);
        history.scroll_page_up();
        let before = render(&mut history, 4);

        history.push_answer_chunk("\ntwo\nthree".to_owned());

        assert_eq!(render(&mut history, 4), before);
    }

    #[test]
    fn paging_down_to_the_end_follows_the_growing_answer_again() {
        let mut history = history_with_messages(10);
        history.push_answer_chunk("one".to_owned());
        render(&mut history, 4);
        history.scroll_page_up();
        history.push_answer_chunk("\ntwo".to_owned());

        history.scroll_page_down();
        history.scroll_page_down();
        history.push_answer_chunk("\nthree\nfour".to_owned());

        let screen = render_to_text(&mut history, 30, 4);
        assert_eq!(rows(&screen, 30), ["two", "three", "four", ""]);
    }

    #[test]
    fn a_history_shorter_than_the_screen_follows_the_answer_after_page_up() {
        let mut history = History::default();
        history.push_answer_chunk("one".to_owned());
        render(&mut history, 20);
        history.scroll_page_up();

        history.push_answer_chunk("\nmore".repeat(20));
        history.push_answer_chunk("\nlast".to_owned());

        assert!(render(&mut history, 20).contains("last"));
    }
}
