use std::time::Instant;

use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::Stylize,
    text::{Line, Text},
    widgets::{Paragraph, Widget, Wrap},
};

use crate::banner::Banner;

const WRAP: Wrap = Wrap { trim: false };

/// The banner, then the messages, then the queued messages. Each entry remembers how many
/// lines it wraps to, so a frame wraps only the entries in view.
pub(crate) struct History {
    banner: Banner,
    entries: Vec<Entry>,
    /// The sum of every entry's `line_count`, so a frame need not add them up.
    rows: usize,
    /// Sent during a turn, not in the conversation yet. They stay below the entries, also
    /// below a streamed answer that grows.
    queued: Vec<String>,
    /// The rows `queued` wraps to at `width`.
    queued_rows: usize,
    /// The index of the answer that is still streaming. A message sent during the turn goes
    /// below it, so it need not be the last entry.
    streamed_answer: Option<usize>,
    /// The width every entry's `line_count` is for.
    width: u16,
    /// The height of the last frame: one page of scrolling.
    height: u16,
    /// The first row of the window. `None` while the view is at the bottom: it then follows
    /// the newest line.
    scrolled_top: Option<usize>,
}

struct Entry {
    content: Content,
    /// The row the entry starts at: the sum of the `line_count`s above it, so a frame can
    /// find the entry in view by binary search.
    start: usize,
    line_count: usize,
}

enum Content {
    Banner,
    /// Stands where the messages go until the first one arrives.
    NoMessages,
    UserMessage(String),
    Answer(String),
    /// Where a cancelled turn stopped. It stands for the note the model gets.
    Cancelled,
    Error(String),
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
    fn push_user_message(&mut self, text: String) {
        self.drop_no_messages();
        self.push(Content::UserMessage(text));
    }

    pub(crate) fn push_queued_message(&mut self, text: String) {
        self.drop_no_messages();
        self.queued.push(text);
        self.count_queued_lines();
    }

    /// The messages joined the conversation in the order they were queued: they leave the
    /// front of the queue and show as user messages.
    pub(crate) fn push_sent_messages(&mut self, messages: Vec<String>) {
        self.queued.drain(..messages.len().min(self.queued.len()));
        self.count_queued_lines();

        for text in messages {
            self.push_user_message(text);
        }
    }

    fn count_queued_lines(&mut self) {
        let mut lines = Vec::new();
        push_queued_lines(&self.queued, &mut lines);
        self.queued_rows = Paragraph::new(lines).wrap(WRAP).line_count(self.width);
    }

    fn drop_no_messages(&mut self) {
        if let Some(Entry {
            content: Content::NoMessages,
            ..
        }) = self.entries.last()
        {
            self.pop();
        }
    }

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

    pub(crate) fn push_cancelled(&mut self) {
        self.push(Content::Cancelled);
    }

    pub(crate) fn push_error(&mut self, message: String) {
        self.push(Content::Error(message));
    }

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

    fn push(&mut self, content: Content) {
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
    fn wrap_to(&mut self, width: u16) {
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

    /// The first row of the window `height` rows high that is in view.
    fn window_top(&self, height: u16) -> usize {
        let newest = self.newest_window_top(height);
        self.scrolled_top.map_or(newest, |top| top.min(newest))
    }

    /// The first row of the window that ends with the newest line.
    fn newest_window_top(&self, height: u16) -> usize {
        (self.rows + self.queued_rows).saturating_sub(usize::from(height))
    }

    /// The lines of the entries that hold rows `top` to `top + height`, and how many of the
    /// rows they wrap to lie above `top`.
    fn window(&self, top: usize, height: u16) -> (Vec<Line<'_>>, usize) {
        let first = self
            .entries
            .partition_point(|entry| entry.start <= top)
            .saturating_sub(1);

        let mut lines = Vec::new();
        let mut in_view = self.entries.iter().skip(first);
        // With the queue taller than the window, `top` may lie below the last entry.
        let hidden_rows = in_view.next().map_or(0, |entry| {
            let end = entry.start + entry.line_count;
            self.push_last_rows(entry, end.saturating_sub(top), &mut lines)
                + top.saturating_sub(end)
        });
        let bottom = top + usize::from(height);
        for entry in in_view.take_while(|entry| entry.start < bottom) {
            push_entry_lines(entry.content.lines(&self.banner), &mut lines);
        }
        // The queue starts below the last entry.
        if self.rows < bottom {
            push_queued_lines(&self.queued, &mut lines);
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
                let needed = covered <= rows;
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

impl Content {
    fn line_count(&self, banner: &Banner, width: u16) -> usize {
        let mut lines = Vec::new();
        push_entry_lines(self.lines(banner), &mut lines);
        Paragraph::new(lines).wrap(WRAP).line_count(width)
    }

    /// The lines from either end, so a frame can take only the end of the first entry in view.
    fn lines(&self, banner: &Banner) -> Box<dyn DoubleEndedIterator<Item = Line<'_>> + '_> {
        match self {
            Self::Banner => Box::new(banner.lines().into_iter().chain([Line::default()])),
            Self::NoMessages => Box::new([Line::from("No messages yet".dark_gray())].into_iter()),
            Self::UserMessage(text) => Box::new(message_lines(text)),
            Self::Answer(text) => Box::new(answer_lines(text)),
            Self::Cancelled => Box::new(cancelled_lines().into_iter()),
            Self::Error(message) => Box::new(error_lines(message)),
        }
    }
}

/// Adds the lines of one entry.
fn push_entry_lines<'a>(entry_lines: impl Iterator<Item = Line<'a>>, lines: &mut Vec<Line<'a>>) {
    #[cfg(test)]
    let first_line = lines.len();

    lines.extend(entry_lines);

    #[cfg(test)]
    tests::record_wrapped_entry(lines.get(first_line));
}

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

/// The message, then a blank line to set it apart.
fn message_lines(message: &str) -> impl DoubleEndedIterator<Item = Line<'_>> {
    prefixed_lines(message).chain([Line::default()])
}

/// The message with a `›` before its first line.
fn prefixed_lines(message: &str) -> impl DoubleEndedIterator<Item = Line<'_>> {
    fn prefixed<'a>(prefix: &'static str, line: &'a str) -> Line<'a> {
        Line::from(vec![prefix.dark_gray(), line.into()])
    }

    let mut text = message.lines();
    let first = text.next().map(|line| prefixed("› ", line));
    let rest = text.map(|line| prefixed("  ", line));
    first.into_iter().chain(rest)
}

/// Each message dimmed like a user message, then a hint under the last one.
fn push_queued_lines<'a>(messages: &'a [String], lines: &mut Vec<Line<'a>>) {
    let Some((last, others)) = messages.split_last() else {
        return;
    };
    #[cfg(test)]
    let first_line = lines.len();

    for message in others {
        lines.extend(message_lines(message).map(Line::dark_gray));
    }
    lines.extend(prefixed_lines(last).map(Line::dark_gray));
    lines.push(Line::from(
        "  queued · Esc to interrupt and send now".dark_gray(),
    ));
    lines.push(Line::default());

    #[cfg(test)]
    tests::record_wrapped_entry(lines.get(first_line));
}

/// The rows the lines of `text` wrap to, as part of an answer.
fn text_rows(text: &str, width: u16) -> usize {
    Paragraph::new(text.lines().collect::<Text>())
        .wrap(WRAP)
        .line_count(width)
}

/// Plain text, then a blank line to set it apart.
fn answer_lines(answer: &str) -> impl DoubleEndedIterator<Item = Line<'_>> {
    answer.lines().map(Line::from).chain([Line::default()])
}

/// Dimmed, then a blank line to set it apart.
fn cancelled_lines() -> [Line<'static>; 2] {
    [Line::from("⏹ Interrupted".dark_gray()), Line::default()]
}

/// In red, then a blank line to set it apart.
fn error_lines(message: &str) -> impl DoubleEndedIterator<Item = Line<'_>> {
    message
        .lines()
        .map(|line| Line::from(line.red()))
        .chain([Line::default()])
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, collections::BTreeSet};

    use ratatui::style::Color;

    use super::*;
    use crate::test_support::{render_to_buffer, render_to_text, rows};

    thread_local! {
        /// The first line of each entry wrapped so far.
        static WRAPPED_ENTRIES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    pub(super) fn record_wrapped_entry(first_line: Option<&Line<'_>>) {
        let first_line = first_line.map(ToString::to_string).unwrap_or_default();
        WRAPPED_ENTRIES.with_borrow_mut(|wrapped| wrapped.push(first_line));
    }

    #[test]
    fn shows_a_hint_when_empty() {
        assert!(render(&mut History::default(), 3).contains("No messages yet"));
    }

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

    #[test]
    fn a_queued_message_shows_dimmed_with_a_hint_below() {
        let mut history = History::default();
        history.push_user_message("Hi".to_owned());
        render_to_text(&mut history, 50, 4);

        history.push_queued_message("Again".to_owned());

        let screen = render_to_text(&mut history, 50, 4);
        assert_eq!(
            rows(&screen, 50),
            [
                "",
                "› Again",
                "  queued · Esc to interrupt and send now",
                ""
            ]
        );
        let buffer = render_to_buffer(&mut history, Rect::new(0, 0, 50, 4));
        assert_eq!(buffer[(2, 1)].fg, Color::DarkGray);
    }

    #[test]
    fn two_queued_messages_share_one_hint_under_the_last() {
        let mut history = History::default();

        history.push_queued_message("First".to_owned());
        history.push_queued_message("Second".to_owned());

        let screen = render_to_text(&mut history, 50, 5);
        assert_eq!(
            rows(&screen, 50),
            [
                "› First",
                "",
                "› Second",
                "  queued · Esc to interrupt and send now",
                ""
            ]
        );
    }

    #[test]
    fn shows_the_end_of_a_queue_taller_than_the_screen() {
        let mut history = History::default();
        history.push_user_message("Hi".to_owned());

        history.push_queued_message("First".to_owned());
        history.push_queued_message("Second".to_owned());

        let screen = render_to_text(&mut history, 50, 2);
        assert_eq!(
            rows(&screen, 50),
            ["  queued · Esc to interrupt and send now", ""]
        );
    }

    #[test]
    fn queued_messages_stay_below_a_growing_answer() {
        let mut history = History::default();
        history.push_answer_chunk("Hel".to_owned());

        history.push_queued_message("Again".to_owned());
        history.push_answer_chunk("lo".to_owned());

        let screen = render_to_text(&mut history, 50, 5);
        assert_eq!(
            rows(&screen, 50),
            [
                "Hello",
                "",
                "› Again",
                "  queued · Esc to interrupt and send now",
                ""
            ]
        );
    }

    #[test]
    fn a_view_scrolled_up_wraps_no_queued_message() {
        let mut history = history_with_messages(20);
        history.push_queued_message("Again".to_owned());
        render(&mut history, 4);
        history.scroll_page_up();

        let wrapped = wrapped_entries_during(|| {
            render(&mut history, 4);
        });

        assert!(!wrapped.contains("› Again"), "{wrapped:?}");
    }

    #[test]
    fn sent_messages_leave_the_queue_as_user_messages() {
        let mut history = History::default();
        history.push_queued_message("First".to_owned());
        history.push_queued_message("Second".to_owned());
        render_to_text(&mut history, 50, 5);

        history.push_sent_messages(vec!["First".to_owned()]);

        let screen = render_to_text(&mut history, 50, 5);
        assert_eq!(
            rows(&screen, 50),
            [
                "› First",
                "",
                "› Second",
                "  queued · Esc to interrupt and send now",
                ""
            ]
        );
        let buffer = render_to_buffer(&mut history, Rect::new(0, 0, 50, 5));
        assert_eq!(buffer[(2, 0)].fg, Color::Reset);
        assert_eq!(buffer[(2, 2)].fg, Color::DarkGray);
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

    fn history_with_messages(count: usize) -> History {
        let mut history = History::default();
        for number in 0..count {
            history.push_user_message(format!("message {number}"));
        }
        history
    }

    /// The first line of each entry that `work` wraps, to count its lines or to draw it.
    fn wrapped_entries_during(work: impl FnOnce()) -> BTreeSet<String> {
        WRAPPED_ENTRIES.with_borrow_mut(Vec::clear);
        work();
        WRAPPED_ENTRIES.take().into_iter().collect()
    }

    fn render(history: &mut History, height: u16) -> String {
        render_to_text(history, 30, height)
    }
}
