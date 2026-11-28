use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::Stylize,
    text::Line,
    widgets::{Block, Borders, Paragraph, Widget},
};

#[derive(Default)]
pub(crate) struct ChatInput {
    text: String,
}

impl ChatInput {
    pub(crate) fn handle_key(&mut self, key: KeyEvent) {
        if let KeyCode::Char(character) = key.code
            && !has_chord_modifier(key)
        {
            self.text.push(character);
        } else if key.code == KeyCode::Backspace {
            self.text.pop();
        }
    }
}

/// Ctrl and Alt make a shortcut, not text. Shift only changes the letter.
fn has_chord_modifier(key: KeyEvent) -> bool {
    key.modifiers
        .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
}

impl Widget for &ChatInput {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let line = if self.text.is_empty() {
            Line::from("Type a message".dark_gray())
        } else {
            Line::from(self.text.as_str())
        };

        Paragraph::new(line)
            .block(Block::new().borders(Borders::TOP | Borders::BOTTOM))
            .render(area, buf);
    }
}

#[cfg(test)]
mod tests {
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
