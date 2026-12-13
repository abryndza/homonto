use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::Stylize,
    text::Line,
    widgets::{Paragraph, Widget, Wrap},
};

use crate::components::history::banner::Banner;

/// Draws the history in an area and tells where its parts are there.
pub(super) struct HistoryView<'a> {
    pub(super) banner: &'a Banner,
    pub(super) user_messages: &'a [String],
}

impl HistoryView<'_> {
    /// Where the banner horse is on screen when the history is drawn in `area`. `None` once
    /// it has scrolled out of view, or when `area` is so narrow that the banner wraps.
    pub(super) fn horse_area(&self, area: Rect) -> Option<Rect> {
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

impl Widget for HistoryView<'_> {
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
        assert!(render(&[], 30, 3).contains("No messages yet"));
    }

    #[test]
    fn starts_with_the_banner() {
        let screen = render(&["Hello"], 60, 12);

        let banner = screen.find("homonto v").expect("no banner");
        let message = screen.find("› Hello").expect("no message");
        assert!(banner < message);
    }

    #[test]
    fn finds_the_horse_while_the_banner_is_in_view() {
        let horse = horse_area(&[], Rect::new(0, 2, 60, 12));

        assert_eq!(horse, Some(Rect::new(3, 3, 10, 4)));
    }

    #[test]
    fn the_horse_scrolls_away_with_the_history() {
        let horse = horse_area(&["first", "second", "third"], Rect::new(0, 0, 60, 6));

        assert_eq!(horse, None);
    }

    #[test]
    fn shows_user_messages_in_order() {
        let screen = render(&["first", "second"], 30, 10);

        let first = screen.find("› first").expect("no first message");
        let second = screen.find("› second").expect("no second message");
        assert!(first < second);
    }

    #[test]
    fn keeps_the_newest_message_in_view() {
        let screen = render(&["first", "second", "third"], 30, 3);

        assert!(screen.contains("third"));
        assert!(!screen.contains("first"));
    }

    fn render(messages: &[&str], width: u16, height: u16) -> String {
        with_view(messages, |view| render_to_text(view, width, height))
    }

    fn horse_area(messages: &[&str], area: Rect) -> Option<Rect> {
        with_view(messages, |view| view.horse_area(area))
    }

    fn with_view<T>(messages: &[&str], check: impl FnOnce(HistoryView) -> T) -> T {
        let user_messages: Vec<String> = messages.iter().map(ToString::to_string).collect();
        check(HistoryView {
            banner: &Banner::default(),
            user_messages: &user_messages,
        })
    }
}
