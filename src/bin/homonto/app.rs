use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Layout, Rect},
    widgets::{Block, Widget},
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
    #[expect(
        clippy::unused_self,
        reason = "the keys that are not shortcuts will go to the chat input once it takes text"
    )]
    pub(crate) fn handle_key(&mut self, key: KeyEvent) -> Option<Effect> {
        is_ctrl_c(key).then_some(Effect::Quit)
    }
}

fn is_ctrl_c(key: KeyEvent) -> bool {
    key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL)
}

impl Widget for &App {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let [history, chat_input] =
            Layout::vertical([Constraint::Fill(1), Constraint::Length(3)]).areas(area);

        render_framed(&self.history, "History", history, buf);
        render_framed(&self.chat_input, "Message", chat_input, buf);
    }
}

fn render_framed(component: impl Widget, title: &str, area: Rect, buf: &mut Buffer) {
    let block = Block::bordered().title(title);

    component.render(block.inner(area), buf);
    block.render(area, buf);
}

#[cfg(test)]
mod tests {
    use ratatui::buffer::Cell;

    use super::*;

    #[test]
    fn screen_shows_history_above_chat_input() {
        let screen = render(&App::default());

        let history = screen.find("History").expect("no history on screen");
        let chat_input = screen.find("Message").expect("no chat input on screen");
        assert!(history < chat_input);
    }

    #[test]
    fn ctrl_c_quits() {
        let mut app = App::default();

        let effect = app.handle_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));

        assert_eq!(effect, Some(Effect::Quit));
    }

    #[test]
    fn plain_c_does_not_quit() {
        let mut app = App::default();

        let effect = app.handle_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::NONE));

        assert_eq!(effect, None);
    }

    /// The screen as text, row after row.
    fn render(app: &App) -> String {
        let area = Rect::new(0, 0, 30, 10);
        let mut buf = Buffer::empty(area);
        app.render(area, &mut buf);
        buf.content().iter().map(Cell::symbol).collect()
    }
}
