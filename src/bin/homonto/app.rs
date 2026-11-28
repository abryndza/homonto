use crossterm::event::KeyEvent;
use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Layout, Rect},
    widgets::Widget,
};

use crate::{
    chat_input::ChatInput,
    history::History,
    keymap::{self, Command},
};

/// What the event loop has to do after the app handled an event.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Effect {
    Quit,
    CopyToClipboard(String),
}

#[derive(Default)]
pub(crate) struct App {
    history: History,
    chat_input: ChatInput,
}

impl App {
    pub(crate) fn handle_key(&mut self, key: KeyEvent) -> Option<Effect> {
        match keymap::command(key) {
            Some(Command::Interrupt) => Some(self.interrupt()),
            Some(Command::Submit) => {
                self.submit();
                None
            }
            Some(Command::InsertNewline) => {
                self.chat_input.insert_newline();
                None
            }
            None => {
                self.chat_input.handle_key(key);
                None
            }
        }
    }

    pub(crate) fn handle_paste(&mut self, text: &str) {
        self.chat_input.insert_text(text);
    }

    fn interrupt(&mut self) -> Effect {
        if self.chat_input.has_selection() {
            Effect::CopyToClipboard(self.chat_input.copy_selection())
        } else {
            Effect::Quit
        }
    }

    fn submit(&mut self) {
        if let Some(text) = self.chat_input.take_text() {
            self.history.push_user_message(text);
        }
    }
}

impl Widget for &App {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let chat_input_height = self.chat_input.height(area.width);
        let [history, chat_input] =
            Layout::vertical([Constraint::Fill(1), Constraint::Length(chat_input_height)])
                .areas(area);

        self.history.render(history, buf);
        self.chat_input.render(chat_input, buf);
    }
}

#[cfg(test)]
mod tests {
    use crossterm::event::KeyCode;

    use super::*;
    use crate::test_support::{ctrl, key, render_to_text, shift, type_text};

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
    fn enter_moves_the_message_to_history() {
        let mut app = App::default();
        type_text(|key| drop_effect(&mut app, key), "Hello");

        app.handle_key(key(KeyCode::Enter));

        let screen = render(&app);
        assert!(screen.contains("› Hello"));
        assert!(screen.contains("Type a message"));
    }

    #[test]
    fn ctrl_c_quits_when_nothing_is_selected() {
        let mut app = App::default();
        type_text(|key| drop_effect(&mut app, key), "Hello");

        assert_eq!(app.handle_key(ctrl('c')), Some(Effect::Quit));
    }

    #[test]
    fn ctrl_c_copies_the_selection() {
        let mut app = App::default();
        type_text(|key| drop_effect(&mut app, key), "Hello");
        app.handle_key(shift(KeyCode::Left));
        app.handle_key(shift(KeyCode::Left));

        let effect = app.handle_key(ctrl('c'));

        assert_eq!(effect, Some(Effect::CopyToClipboard("lo".to_owned())));
    }

    #[test]
    fn pasted_newlines_stay_in_the_chat_input() {
        let mut app = App::default();

        app.handle_paste("first\rsecond");

        let screen = render(&app);
        assert!(screen.contains("first"));
        assert!(screen.contains("second"));
        assert!(screen.contains("No messages yet"));
    }

    fn drop_effect(app: &mut App, key: KeyEvent) {
        assert_eq!(app.handle_key(key), None);
    }

    fn render(app: &App) -> String {
        render_to_text(app, 30, 10)
    }
}
