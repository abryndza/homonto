use std::time::Instant;

use ratatui::{
    buffer::Buffer,
    layout::Rect,
    text::Line,
    widgets::{Paragraph, Widget, Wrap},
};

use crate::{
    banner::Banner,
    history::{entries::History, queue::push_queued_lines},
};

impl Widget for &mut History {
    fn render(self, area: Rect, buf: &mut Buffer) {
        // Wraps the whole history on every frame, so a frame costs more the longer the
        // conversation grows. Accepted for now: wrapping only the entries in view is #145.
        let paragraph = self.paragraph();
        let newest_top = newest_top(&paragraph, area);
        let top = u16::try_from(self.window_top(newest_top)).unwrap_or(u16::MAX);
        paragraph.scroll((top, 0)).render(area, buf);
        self.height = area.height;
        self.newest_top = newest_top;
    }
}

impl History {
    pub(crate) fn play_banner(&mut self, now: Instant) {
        self.banner.play_random(now);
    }

    pub(crate) fn advance_banner(&mut self, now: Instant) {
        self.banner.advance(now);
    }

    pub(crate) fn is_banner_playing(&self) -> bool {
        self.banner.is_playing()
    }

    /// Where the banner horse is on screen when the history is drawn in `area`. `None` while
    /// it has scrolled out of view, or when `area` is so narrow that the banner wraps.
    pub(crate) fn horse_area(&self, area: Rect) -> Option<Rect> {
        let banner_width = self.banner.lines().iter().map(Line::width).max();
        if banner_width > Some(usize::from(area.width)) {
            return None;
        }

        let newest_top = newest_top(&self.paragraph(), area);
        let top = u16::try_from(self.window_top(newest_top)).unwrap_or(u16::MAX);
        let horse = Banner::HORSE_AREA;
        let hidden_rows = top.saturating_sub(horse.y);
        let visible_rows = horse.height.saturating_sub(hidden_rows);
        if visible_rows == 0 {
            return None;
        }

        let on_screen = Rect::new(
            area.x + horse.x,
            area.y + horse.y.saturating_sub(top),
            horse.width,
            visible_rows,
        );
        Some(on_screen.intersection(area))
    }

    fn paragraph(&self) -> Paragraph<'_> {
        let mut lines: Vec<Line> = self
            .entries
            .iter()
            .flat_map(|entry| entry.lines(&self.banner))
            .collect();
        push_queued_lines(&self.queued, &mut lines);
        Paragraph::new(lines).wrap(Wrap { trim: false })
    }
}

/// The first row of the window in `area` that ends with the newest line.
fn newest_top(paragraph: &Paragraph, area: Rect) -> usize {
    paragraph
        .line_count(area.width)
        .saturating_sub(usize::from(area.height))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        history::test_support::{history_with_messages, render},
        test_support::{render_to_text, rows},
    };

    #[test]
    fn finds_the_horse_while_the_banner_is_in_view() {
        let area = Rect::new(0, 2, 60, 12);

        let horse = History::default().horse_area(area);

        assert_eq!(horse, Some(Rect::new(3, 3, 10, 4)));
    }

    #[test]
    fn the_horse_scrolls_away_with_the_history() {
        let history = history_with_messages(10);

        assert_eq!(history.horse_area(Rect::new(0, 0, 60, 6)), None);
    }

    #[test]
    fn keeps_the_newest_message_in_view() {
        let mut history = history_with_messages(10);

        let screen = render(&mut history, 3);

        assert!(screen.contains("message 9"));
        assert!(!screen.contains("message 0"));
    }

    #[test]
    fn shows_the_end_of_a_message_taller_than_the_screen() {
        let mut history = History::default();
        history.push_user_message("one\ntwo\nthree\nfour".to_owned());

        let screen = render_to_text(&mut history, 8, 3);

        assert_eq!(rows(&screen, 8), ["  three", "  four", ""]);
    }

    #[test]
    fn shows_the_end_of_a_wrapped_line_split_by_the_top_of_the_screen() {
        let mut history = History::default();
        history.push_user_message("one two three four five six".to_owned());

        let screen = render_to_text(&mut history, 10, 3);

        assert_eq!(rows(&screen, 10), ["three four", "five six", ""]);
    }
}
