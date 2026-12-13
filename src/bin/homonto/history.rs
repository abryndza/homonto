use std::time::Instant;

use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::Stylize,
    text::Line,
    widgets::{Paragraph, Widget, Wrap},
};

use crate::banner::Banner;

/// The banner, then the messages.
#[derive(Default)]
pub(crate) struct History {
    banner: Banner,
    user_messages: Vec<String>,
}

impl History {
    pub(crate) fn push_user_message(&mut self, text: String) {
        self.user_messages.push(text);
    }

    pub(crate) fn play_banner(&mut self, now: Instant) {
        self.banner.play_random(now);
    }

    pub(crate) fn advance_banner(&mut self, now: Instant) {
        self.banner.advance(now);
    }

    pub(crate) fn is_banner_playing(&self) -> bool {
        self.banner.is_playing()
    }

    /// Where the banner horse is on screen when the history is drawn in `area`. `None` once
    /// it has scrolled out of view, or when `area` is so narrow that the banner wraps.
    pub(crate) fn horse_area(&self, area: Rect) -> Option<Rect> {
        let banner_width = self.banner.lines().iter().map(Line::width).max();
        if banner_width > Some(usize::from(area.width)) {
            return None;
        }

        let top = scroll_top(&self.paragraph(), area);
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
        let mut lines: Vec<Line> = self.banner.lines();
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
        Paragraph::new(lines).wrap(Wrap { trim: false })
    }
}

impl Widget for &History {
    fn render(self, area: Rect, buf: &mut Buffer) {
        // Lays out the whole history on every draw. Fine while it holds only user messages;
        // streamed answers will need the cache from the history design.
        let paragraph = self.paragraph();
        let top = scroll_top(&paragraph, area);
        paragraph.scroll((top, 0)).render(area, buf);
    }
}

/// How many lines scroll out at the top to keep the newest one in view.
fn scroll_top(paragraph: &Paragraph, area: Rect) -> u16 {
    let overflow = paragraph
        .line_count(area.width)
        .saturating_sub(usize::from(area.height));
    u16::try_from(overflow).unwrap_or(u16::MAX)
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
        let history = history_with_messages(10);

        let screen = render(&history, 3);

        assert!(screen.contains("message 9"));
        assert!(!screen.contains("message 0"));
    }

    #[test]
    fn shows_the_end_of_a_message_taller_than_the_screen() {
        let mut history = History::default();
        history.push_user_message("one\ntwo\nthree\nfour".to_owned());

        let screen = render_to_text(&history, 8, 3);

        assert_eq!(rows(&screen, 8), ["  three", "  four", ""]);
    }

    #[test]
    fn shows_the_end_of_a_wrapped_line_split_by_the_top_of_the_screen() {
        let mut history = History::default();
        history.push_user_message("one two three four five six".to_owned());

        let screen = render_to_text(&history, 10, 3);

        assert_eq!(rows(&screen, 10), ["three four", "five six", ""]);
    }

    #[test]
    fn a_new_width_lays_the_history_out_again() {
        let mut history = History::default();
        history.push_user_message("one two three four".to_owned());
        render_to_text(&history, 30, 4);

        let screen = render_to_text(&history, 10, 4);

        assert_eq!(rows(&screen, 10), ["", "› one two", "three four", ""]);
    }

    fn history_with_messages(count: usize) -> History {
        let mut history = History::default();
        for number in 0..count {
            history.push_user_message(format!("message {number}"));
        }
        history
    }

    /// The screen's rows without the spaces that pad them to `width`.
    fn rows(screen: &str, width: usize) -> Vec<String> {
        let characters: Vec<char> = screen.chars().collect();
        characters
            .chunks(width)
            .map(|row| row.iter().collect::<String>().trim_end().to_owned())
            .collect()
    }

    fn render(history: &History, height: u16) -> String {
        render_to_text(history, 30, height)
    }
}
