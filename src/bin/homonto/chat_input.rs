use std::mem;

use crossterm::event::KeyEvent;
use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::Style,
    widgets::{Block, Borders, Widget},
};
use ratatui_textarea::TextArea;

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
    textarea.set_block(Block::new().borders(Borders::TOP | Borders::BOTTOM));
    textarea.set_placeholder_text("Type a message");
    textarea.set_placeholder_style(Style::new().dark_gray());
    // The default underlines the line with the cursor, which looks odd in a one-line input.
    textarea.set_cursor_line_style(Style::new());
    textarea
}

impl ChatInput {
    pub(crate) fn handle_key(&mut self, key: KeyEvent) {
        self.textarea.input(key);
    }

    pub(crate) fn insert_newline(&mut self) {
        self.textarea.insert_newline();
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

    fn render(input: &ChatInput) -> String {
        render_to_text(input, 30, 3)
    }
}
