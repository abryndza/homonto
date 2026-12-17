use std::mem;

use crossterm::event::KeyEvent;
use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::Style,
    text::Text,
    widgets::{Block, Borders, Padding, Paragraph, Widget, Wrap},
};
use ratatui_textarea::{TextArea, WrapMode};

use super::SIDE_PADDING;

/// The input grows with its text up to this many rows; past that it scrolls to the cursor.
const MAX_TEXT_ROWS: u16 = 8;
const BORDER_ROWS: u16 = 2;

pub(crate) struct ChatInput {
    textarea: TextArea<'static>,
}

impl Default for ChatInput {
    fn default() -> Self {
        Self {
            textarea: empty_textarea(),
        }
    }
}

fn empty_textarea() -> TextArea<'static> {
    let mut textarea = TextArea::default();
    textarea.set_block(frame());
    textarea.set_placeholder_text("Type a message");
    textarea.set_placeholder_style(Style::new().dark_gray());
    // The default underlines the line with the cursor, which looks odd in a chat input.
    textarea.set_cursor_line_style(Style::new());
    textarea.set_wrap_mode(WrapMode::WordOrGlyph);
    textarea
}

/// The borders above and below the text, and the padding on its sides.
fn frame() -> Block<'static> {
    Block::new()
        .borders(Borders::TOP ^ /* ~ changed by cargo-mutants ~ */ Borders::BOTTOM)
        .padding(Padding::horizontal(SIDE_PADDING))
}

impl ChatInput {
    pub(crate) fn handle_key(&mut self, key: KeyEvent) {
        self.textarea.input(key);
    }

    pub(crate) fn insert_newline(&mut self) {
        self.textarea.insert_newline();
    }

    /// Terminals paste line breaks as `\r`, which the textarea doesn't take as one.
    pub(crate) fn insert_text(&mut self, text: &str) {
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        self.textarea.insert_str(text);
    }

    /// Rows the input needs at this width, borders included.
    pub(crate) fn height(&self, width: u16) -> u16 {
        // Borrowing through a shorter lifetime: `lines` ties its borrow to the textarea's own.
        let textarea: &TextArea<'_> = &self.textarea;
        let text = Text::from_iter(textarea.lines().iter().map(String::as_str));

        // The textarea doesn't expose its wrapped row count, so ratatui's word wrap stands in.
        // Where the two differ by a row, the textarea scrolls to the cursor and nothing is lost.
        let rows = Paragraph::new(text)
            .wrap(Wrap { trim: false })
            .line_count(frame().inner(Rect::new(0, 0, width, 0)).width);
        u16::try_from(rows)
            .unwrap_or(u16::MAX)
            .clamp(1, MAX_TEXT_ROWS)
            + BORDER_ROWS
    }

    /// Empties the input. `None` if it held only whitespace, which is dropped.
    pub(crate) fn take_text(&mut self) -> Option<String> {
        let textarea = mem::replace(&mut self.textarea, empty_textarea());
        let text = textarea.into_lines().join("\n");

        (!text.trim().is_empty()).then_some(text)
    }

    pub(crate) fn has_selection(&self) -> bool {
        self.textarea
            .selection_range()
            .is_some_and(|(start, end)| start != end)
    }

    pub(crate) fn copy_selection(&mut self) -> String {
        self.textarea.copy();
        self.textarea.yank_text()
    }
}

impl Widget for &ChatInput {
    fn render(self, area: Rect, buf: &mut Buffer) {
        self.textarea.render(area, buf);
    }
}

#[cfg(test)]
mod tests {
    use crossterm::event::KeyCode;

    use super::*;
    use crate::test_support::{ctrl, key, render_to_text, shift, type_text};

    #[test]
    fn shows_a_hint_when_empty() {
        let input = ChatInput::default();

        assert!(render(&input).contains("Type a message"));
    }

    #[test]
    fn shows_typed_text() {
        let mut input = ChatInput::default();

        type_text(|key| input.handle_key(key), "Hello");

        assert!(render(&input).contains("Hello"));
    }

    #[test]
    fn backspace_removes_the_last_character() {
        let mut input = ChatInput::default();
        type_text(|key| input.handle_key(key), "Hello");

        input.handle_key(key(KeyCode::Backspace));

        let screen = render(&input);
        assert!(screen.contains("Hell"));
        assert!(!screen.contains("Hello"));
    }

    #[test]
    fn ctrl_with_a_letter_types_nothing() {
        let mut input = ChatInput::default();

        input.handle_key(ctrl('o'));

        assert!(render(&input).contains("Type a message"));
    }

    #[test]
    fn take_text_returns_the_lines_and_empties_the_input() {
        let mut input = ChatInput::default();
        type_text(|key| input.handle_key(key), "first");
        input.insert_newline();
        type_text(|key| input.handle_key(key), "second");

        assert_eq!(input.take_text().as_deref(), Some("first\nsecond"));
        assert!(render(&input).contains("Type a message"));
    }

    #[test]
    fn take_text_drops_whitespace_only_text() {
        let mut input = ChatInput::default();
        type_text(|key| input.handle_key(key), "   ");

        assert_eq!(input.take_text(), None);
    }

    #[test]
    fn copy_selection_returns_the_selected_text() {
        let mut input = ChatInput::default();
        type_text(|key| input.handle_key(key), "Hello");
        for _ in 0..3 {
            input.handle_key(shift(KeyCode::Left));
        }

        assert!(input.has_selection());
        assert_eq!(input.copy_selection(), "llo");
    }

    #[test]
    fn no_selection_without_shift() {
        let mut input = ChatInput::default();
        type_text(|key| input.handle_key(key), "Hello");
        input.handle_key(key(KeyCode::Left));

        assert!(!input.has_selection());
    }

    #[test]
    fn pasted_text_keeps_every_line() {
        let mut input = ChatInput::default();

        input.insert_text("first\r\nsecond\rthird");

        assert_eq!(input.take_text().as_deref(), Some("first\nsecond\nthird"));
    }

    #[test]
    fn empty_input_takes_one_row_of_text() {
        assert_eq!(ChatInput::default().height(30), 3);
    }

    #[test]
    fn grows_with_each_line() {
        let mut input = ChatInput::default();

        input.insert_text("one\ntwo\nthree");

        assert_eq!(input.height(30), 5);
    }

    #[test]
    fn wraps_a_long_line_instead_of_scrolling_sideways() {
        let mut input = ChatInput::default();
        input.insert_text("a message longer than the input");

        let height = input.height(20);

        assert_eq!(height, 4);
        let screen = render_to_text(&input, 20, height);
        assert!(screen.contains("a message longer"));
        assert!(screen.contains("than the input"));
    }

    #[test]
    fn a_line_as_wide_as_the_space_between_the_paddings_takes_one_row() {
        let mut input = ChatInput::default();

        input.insert_text(&"x".repeat(18));

        assert_eq!(input.height(20), 3);
    }

    #[test]
    fn a_line_that_reaches_into_the_padding_wraps() {
        let mut input = ChatInput::default();

        input.insert_text(&"x".repeat(19));

        assert_eq!(input.height(20), 4);
    }

    #[test]
    fn stops_growing_at_the_limit() {
        let mut input = ChatInput::default();

        input.insert_text(&"line\n".repeat(20));

        assert_eq!(input.height(30), MAX_TEXT_ROWS + BORDER_ROWS);
    }

    fn render(input: &ChatInput) -> String {
        render_to_text(input, 30, 3)
    }
}
