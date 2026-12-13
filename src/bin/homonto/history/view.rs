use std::time::Instant;

use ratatui::{
    buffer::Buffer,
    layout::Rect,
    text::Line,
    widgets::{Paragraph, Widget},
};

use crate::{
    banner::Banner,
    history::{
        content::{WRAP, push_entry_lines},
        entries::{Entry, History},
    },
};

impl Widget for &mut History {
    fn render(self, area: Rect, buf: &mut Buffer) {
        self.wrap_to(area.width);
        self.height = area.height;
        let top = self.window_top(area.height);

        let (lines, hidden_rows) = self.window(top, area.height);
        let scroll = u16::try_from(hidden_rows).unwrap_or(u16::MAX);
        Paragraph::new(lines)
            .wrap(WRAP)
            .scroll((scroll, 0))
            .render(area, buf);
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
    pub(crate) fn horse_area(&mut self, area: Rect) -> Option<Rect> {
        let banner_width = self.banner.lines().iter().map(Line::width).max();
        if banner_width > Some(usize::from(area.width)) {
            return None;
        }

        self.wrap_to(area.width);
        let top = u16::try_from(self.window_top(area.height)).unwrap_or(u16::MAX);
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

    /// The first row of the window that ends with the newest line.
    pub(super) fn newest_window_top(&self, height: u16) -> usize {
        self.rows.saturating_sub(usize::from(height))
    }

    /// The lines of the entries that hold rows `top` to `top + height`, and how many of the
    /// rows they wrap to lie above `top`. The search walks back from the newest entry, so it
    /// passes only the entries below `top`.
    fn window(&self, top: usize, height: u16) -> (Vec<Line<'_>>, usize) {
        let mut start = self.rows;
        let first = self.entries.iter().rposition(|entry| {
            start -= entry.line_count;
            start <= top
        });

        let mut lines = Vec::new();
        let mut in_view = self
            .entries
            .iter()
            .skip(first.unwrap_or(self.entries.len()));
        let mut entry_start = start;
        let hidden_rows = in_view.next().map_or(0, |entry| {
            entry_start += entry.line_count;
            self.push_last_rows(entry, entry_start - top, &mut lines)
        });
        let bottom = top + usize::from(height);
        let in_view = in_view.take_while(|entry| {
            let starts_in_view = entry_start < bottom;
            entry_start += entry.line_count;
            starts_in_view
        });
        for entry in in_view {
            push_entry_lines(entry.content.lines(&self.banner), &mut lines);
        }
        (lines, hidden_rows)
    }

    /// Adds the lines of `entry` that hold its last `rows` rows, and returns how many of
    /// their rows lie above those. It walks back from the entry's last line, so the lines
    /// above are neither built nor wrapped.
    fn push_last_rows<'a>(
        &self,
        entry: &'a Entry,
        rows: usize,
        lines: &mut Vec<Line<'a>>,
    ) -> usize {
        let mut covered = 0;
        let last_lines: Vec<Line<'a>> = entry
            .content
            .lines(&self.banner)
            .rev()
            .take_while(|line| {
                let needed = covered < rows;
                if needed {
                    covered += Paragraph::new(line.clone())
                        .wrap(WRAP)
                        .line_count(self.width);
                }
                needed
            })
            .collect();
        push_entry_lines(last_lines.into_iter().rev(), lines);
        covered - rows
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
    fn finds_the_horse_while_the_banner_is_in_view() {
        let area = Rect::new(0, 2, 60, 12);

        let horse = History::default().horse_area(area);

        assert_eq!(horse, Some(Rect::new(3, 3, 10, 4)));
    }

    #[test]
    fn the_horse_scrolls_away_with_the_history() {
        let mut history = history_with_messages(10);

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
    fn shows_the_end_of_a_message_with_more_hidden_rows_than_fit_in_a_u16() {
        let mut history = History::default();
        let numbers: Vec<String> = (0..70_000).map(|number| number.to_string()).collect();
        history.push_user_message(numbers.join("\n"));

        let screen = render_to_text(&mut history, 10, 3);

        assert_eq!(rows(&screen, 10), ["  69998", "  69999", ""]);
    }

    #[test]
    fn shows_the_end_of_a_wrapped_line_split_by_the_top_of_the_screen() {
        let mut history = History::default();
        history.push_user_message("one two three four five six".to_owned());

        let screen = render_to_text(&mut history, 10, 3);

        assert_eq!(rows(&screen, 10), ["three four", "five six", ""]);
    }

    #[test]
    fn a_frame_wraps_no_line_above_the_screen() {
        let mut history = History::default();
        history.push_user_message("one\ntwo\nthree\nfour".to_owned());
        render_to_text(&mut history, 8, 3);

        let wrapped = wrapped_entries_during(|| {
            render_to_text(&mut history, 8, 3);
        });

        assert_eq!(wrapped, BTreeSet::from(["  three".to_owned()]));
    }
}
