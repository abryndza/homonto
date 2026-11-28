use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Layout, Rect},
    widgets::Widget,
};

use crate::{chat_input::ChatInput, history::History};

/// What the event loop has to do after the app handled an event.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Effect {
    Quit,
}

#[derive(Default)]
pub(crate) struct App {
    history: History,
    chat_input: ChatInput,
}

impl App {
    pub(crate) fn handle_key(&mut self, key: KeyEvent) -> Option<Effect> {
        if is_ctrl_c(key) {
            return Some(Effect::Quit);
        }

        self.chat_input.handle_key(key);
        None
    }
}

fn is_ctrl_c(key: KeyEvent) -> bool {
    key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL)
}

impl Widget for &App {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let [history, chat_input] =
            Layout::vertical([Constraint::Fill(1), Constraint::Length(3)]).areas(area);

        self.history.render(history, buf);
        self.chat_input.render(chat_input, buf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{ctrl, render_to_text, type_text};

    #[test]
    fn chat_input_sits_below_history() {
        let screen = render(&App::default());

        let history = screen
            .find("No messages yet")
            .expect("no history on screen");
        let chat_input = screen
            .find("Type a message")
            .expect("no chat input on screen");
        assert!(history < chat_input);
    }

    #[test]
    fn typing_goes_to_chat_input() {
        let mut app = App::default();

        type_text(|key| assert_eq!(app.handle_key(key), None), "Hello");

        assert!(render(&app).contains("Hello"));
    }

    #[test]
    fn ctrl_c_quits() {
        let mut app = App::default();

        assert_eq!(app.handle_key(ctrl('c')), Some(Effect::Quit));
    }

    fn render(app: &App) -> String {
        render_to_text(app, 30, 10)
    }
}
