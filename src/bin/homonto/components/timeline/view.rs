use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::Stylize,
    text::Line,
    widgets::{Paragraph, Widget},
};

use crate::{
    components::timeline::{
        anchor::{Anchor, HeaderRows},
        banner::Banner,
        entry::{Entry, user_message_lines, wrapped},
        layout::Layout,
        question::Question,
        thinking::Thinking,
    },
    framework::{Clock, Part},
};

/// Draws the timeline in an area and tells where its parts are there: the header (the
/// banner), the entries, the footer (what the model thinks about and the queued messages), then
/// the open question. Without an anchor the newest row is at the bottom; a timeline shorter than
/// the area starts at its top.
pub(super) struct TimelineView<'a> {
    pub(super) banner: &'a Banner,
    pub(super) entries: &'a [Entry],
    /// Measured at the width of the area the view is drawn in.
    pub(super) layout: &'a Layout,
    pub(super) thinking: Option<&'a Thinking>,
    pub(super) queued_messages: &'a [String],
    pub(super) question: Option<&'a Question>,
    pub(super) anchor: Option<Anchor>,
}

impl TimelineView<'_> {
    /// The first row of the timeline on screen.
    pub(super) fn top(&self, area: Rect) -> usize {
        self.top_of(self.height(area.width), area)
    }

    /// The anchor that puts row `top` at the top of the screen. `None` when the newest row is
    /// in view from there.
    pub(super) fn anchor_at(&self, top: usize, area: Rect) -> Option<Anchor> {
        let height = self.height(area.width);
        (top < height.last_top(area))
            .then(|| Anchor::at(top, HeaderRows(height.header), self.layout))
    }

    fn top_of(&self, height: Height, area: Rect) -> usize {
        let last_top = height.last_top(area);
        self.anchor.map_or(last_top, |anchor| {
            anchor
                .top(HeaderRows(height.header), self.layout)
                .min(last_top)
        })
    }

    /// Rows of the whole timeline at `width`. All but the entries are wrapped on every call: the
    /// header and the footer are a few lines, and a question with a diff of 1000 lines takes
    /// 3 ms. The entries' rows come from the layout.
    fn height(&self, width: u16) -> Height {
        Height {
            header: self.header(None).line_count(width),
            entries: self.layout.total_height(),
            footer: self.footer(width, None).line_count(width),
            question: self.question.map_or(0, |question| question.height(width)),
        }
    }

    /// The banner, a blank line, and a hint while there are no entries. Without a clock the
    /// horse stands still, in as many rows.
    fn header(&self, clock: Option<&mut Clock>) -> Paragraph<'_> {
        let mut lines = self.banner.lines(clock);
        lines.push(Line::default());
        if self.entries.is_empty() {
            lines.push(Line::from("No messages yet".dark_gray()));
        }
        wrapped(lines)
    }

    /// What the model thinks about, then the messages that wait to join the conversation. Each
    /// has a blank line after it. Without a clock the spinner stands still, in as many rows.
    fn footer(&self, width: u16, clock: Option<&mut Clock>) -> Paragraph<'_> {
        let mut lines = Vec::new();
        if let Some(thinking) = self.thinking {
            lines.push(thinking.line(width, clock));
            lines.push(Line::default());
        }
        if !self.queued_messages.is_empty() {
            lines.push(Line::from("Queued".dark_gray()));
        }
        for text in self.queued_messages {
            lines.extend(user_message_lines(text));
            lines.push(Line::default());
        }
        wrapped(lines)
    }

    /// Draws from the bottom up: the question, the footer, then the entries, newest first, until
    /// the area is full, then the end of the header in the rows left over. The rows below the
    /// screen are skipped. Only the entries on screen are wrapped, and only what is on screen asks
    /// `clock` to draw again.
    pub(super) fn draw(self, area: Rect, buf: &mut Buffer, clock: &mut Clock) -> Drawn {
        let height = self.height(area.width);
        let top = self.top_of(height, area);
        let used = fit(height.total(), area.height);
        let mut free = BottomUp {
            area: Rect {
                height: used,
                ..area
            },
            rows_below: height.last_top(area) - top,
        };

        let question = self.question.and_then(|question| {
            let part = free.draw(height.question, || question.paragraph(), buf)?;
            Some((part, height.question))
        });
        free.draw(
            height.footer,
            || self.footer(area.width, Some(&mut *clock)),
            buf,
        );
        for (entry, &rows) in self.entries.iter().zip(self.layout.rows()).rev() {
            if free.is_full() {
                break;
            }
            free.draw(rows, || entry.paragraph(area.width), buf);
        }
        let header = free.draw(height.header, || self.header(Some(clock)), buf);

        Drawn {
            newest_in_view: top == height.last_top(area),
            header,
            question,
        }
    }
}

/// What a frame of the timeline showed, for the clicks until the next one.
pub(super) struct Drawn {
    pub(super) newest_in_view: bool,
    /// Where the banner and the hint above the entries are, if any of them shows.
    pub(super) header: Option<Part>,
    /// Where the question is, if any of it shows, and how many rows it has.
    pub(super) question: Option<(Part, usize)>,
}

/// `rows` limited to `max`, which also takes care of a count too big for a `u16`.
fn fit(rows: usize, max: u16) -> u16 {
    u16::try_from(rows).map_or(max, |rows| rows.min(max))
}

/// Rows of each part of the timeline.
#[derive(Clone, Copy)]
struct Height {
    header: usize,
    entries: usize,
    footer: usize,
    question: usize,
}

impl Height {
    fn total(self) -> usize {
        self.header + self.entries + self.footer + self.question
    }

    /// The first row on screen when the newest one is at the bottom of `area`.
    fn last_top(self, area: Rect) -> usize {
        self.total().saturating_sub(usize::from(area.height))
    }
}

/// The part of an area not drawn yet. It shrinks from the bottom up.
struct BottomUp {
    area: Rect,
    /// Rows below the screen that are still to be skipped.
    rows_below: usize,
}

impl BottomUp {
    fn is_full(&self) -> bool {
        self.area.height == 0
    }

    /// Draws the last rows of a paragraph, which wraps to `rows` rows, at the bottom of the
    /// free area. The rows that don't fit are the first ones. A paragraph below the screen
    /// is not built. Returns where the paragraph shows, `None` when none of it does.
    fn draw<'a>(
        &mut self,
        rows: usize,
        paragraph: impl FnOnce() -> Paragraph<'a>,
        buf: &mut Buffer,
    ) -> Option<Part> {
        if rows <= self.rows_below {
            self.rows_below -= rows;
            return None;
        }

        let rows = rows - self.rows_below;
        self.rows_below = 0;
        let shown = fit(rows, self.area.height);
        self.area.height -= shown;
        let part = Part {
            area: Rect {
                y: self.area.bottom(),
                height: shown,
                ..self.area
            },
            // `scroll` takes a `u16`; with more hidden rows than that, rows from the middle show.
            hidden_rows: u16::try_from(rows - usize::from(shown)).unwrap_or(u16::MAX),
        };
        paragraph()
            .scroll((part.hidden_rows, 0))
            .render(part.area, buf);
        (shown > 0).then_some(part)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;
    use crate::test_support::{render_to_text, rows};

    impl Widget for TimelineView<'_> {
        fn render(self, area: Rect, buf: &mut Buffer) {
            let now = Instant::now();
            self.draw(area, buf, &mut Clock::new(now, now));
        }
    }

    #[test]
    fn shows_a_hint_when_empty() {
        assert!(render(&[], 30, 3).contains("No messages yet"));
    }

    #[test]
    fn the_hint_goes_away_with_the_first_message() {
        assert!(!render(&["Hello"], 30, 12).contains("No messages yet"));
    }

    #[test]
    fn starts_with_the_banner() {
        let screen = render(&["Hello"], 60, 12);

        let banner = screen.find("homonto v").expect("no banner");
        let message = screen.find("› Hello").expect("no message");
        assert!(banner < message);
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

    #[test]
    fn shows_the_end_of_a_message_taller_than_the_screen() {
        let screen = render(&["one\ntwo\nthree\nfour"], 8, 3);

        assert_eq!(rows(&screen, 8), ["  three", "  four", ""]);
    }

    #[test]
    fn shows_the_end_of_a_wrapped_line_split_by_the_top_of_the_screen() {
        let screen = render(&["one two three four five six"], 10, 3);

        assert_eq!(rows(&screen, 10), ["three four", "five six", ""]);
    }

    #[test]
    fn answer_keeps_its_line_breaks() {
        let entries = [Entry::AssistantMessage("one\n\ntwo".to_owned())];
        let mut layout = Layout::default();
        layout.measure(&entries, 5);
        let view = TimelineView {
            banner: &Banner::default(),
            entries: &entries,
            layout: &layout,
            thinking: None,
            queued_messages: &[],
            question: None,
            anchor: None,
        };

        // Three lines of the answer and the blank one after it, as wide as the screen.
        let screen = render_to_text(view, 5, 4);

        assert_eq!(screen, "one       two       ");
    }

    fn render(messages: &[&str], width: u16, height: u16) -> String {
        with_view(messages, width, |view| render_to_text(view, width, height))
    }

    /// The view of `messages`, measured at `width`.
    fn with_view<T>(messages: &[&str], width: u16, check: impl FnOnce(TimelineView) -> T) -> T {
        let entries: Vec<Entry> = messages
            .iter()
            .map(|message| Entry::UserMessage(message.to_string()))
            .collect();
        let mut layout = Layout::default();
        layout.measure(&entries, width);
        check(TimelineView {
            banner: &Banner::default(),
            entries: &entries,
            layout: &layout,
            thinking: None,
            queued_messages: &[],
            question: None,
            anchor: None,
        })
    }
}
