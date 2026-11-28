use crossterm::event::KeyEvent;
use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Style, Stylize},
    widgets::{Block, Borders, Widget},
};
use ratatui_textarea::TextArea;

pub(crate) struct ChatInput {
    textarea: TextArea<'static>,
}

impl Default for ChatInput {
    fn default() -> Self {
        let mut textarea = TextArea::default();
        textarea.set_block(Block::new().borders(Borders::TOP | Borders::BOTTOM));
        textarea.set_placeholder_text("Type a message");
        textarea.set_placeholder_style(Style::new().dark_gray());
        // The default underlines the line with the cursor, which looks odd in a one-line input.
        textarea.set_cursor_line_style(Style::new());
        Self { textarea }
    }
}

impl ChatInput {
    pub(crate) fn handle_key(&mut self, key: KeyEvent) {
        self.textarea.input(key);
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
    use crate::test_support::{ctrl, key, render_to_text, type_text};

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

    fn render(input: &ChatInput) -> String {
        render_to_text(input, 30, 3)
    }
}
