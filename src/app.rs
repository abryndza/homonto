use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Layout, Rect},
    style::{Color, Style},
    widgets::{Block, Widget},
};

use crate::{chat_input::ChatInput, history::History};

const FOCUSED: Color = Color::Cyan;
const UNFOCUSED: Color = Color::DarkGray;

/// What the event loop has to do after the app handled an event.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Effect {
    Quit,
}

#[derive(Default)]
pub(crate) struct App {
    history: History,
    chat_input: ChatInput,
    focus: Focus,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Focus {
    #[default]
    ChatInput,
    History,
}

impl Focus {
    fn next(self) -> Self {
        match self {
            Focus::ChatInput => Focus::History,
            Focus::History => Focus::ChatInput,
        }
    }
}

impl App {
    pub(crate) fn handle_key(&mut self, key: KeyEvent) -> Option<Effect> {
        if is_ctrl_c(key) {
            return Some(Effect::Quit);
        }

        if key.code == KeyCode::Tab {
            self.focus = self.focus.next();
        }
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

        let focus = self.focus;
        render_framed(
            &self.history,
            "History",
            focus == Focus::History,
            history,
            buf,
        );
        render_framed(
            &self.chat_input,
            "Message",
            focus == Focus::ChatInput,
            chat_input,
            buf,
        );
    }
}

/// The app draws the frame, so the components don't need to know about focus.
fn render_framed(component: impl Widget, title: &str, focused: bool, area: Rect, buf: &mut Buffer) {
    let color = if focused { FOCUSED } else { UNFOCUSED };
    let block = Block::bordered()
        .title(title)
        .border_style(Style::new().fg(color));

    component.render(block.inner(area), buf);
    block.render(area, buf);
}

#[cfg(test)]
mod tests {
    use crossterm::event::KeyEvent;

    use super::*;

    #[test]
    fn chat_input_has_focus_at_start() {
        let app = App::default();

        assert!(focused_frame(&app).contains("Message"));
    }

    #[test]
    fn tab_moves_focus_to_history() {
        let mut app = App::default();

        app.handle_key(key(KeyCode::Tab));

        assert!(focused_frame(&app).contains("History"));
    }

    #[test]
    fn second_tab_moves_focus_back_to_chat_input() {
        let mut app = App::default();

        app.handle_key(key(KeyCode::Tab));
        app.handle_key(key(KeyCode::Tab));

        assert!(focused_frame(&app).contains("Message"));
    }

    #[test]
    fn ctrl_c_quits() {
        let mut app = App::default();

        let effect = app.handle_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));

        assert_eq!(effect, Some(Effect::Quit));
    }

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    /// The top row of the frame drawn in the focus color, with its title.
    fn focused_frame(app: &App) -> String {
        let area = Rect::new(0, 0, 30, 10);
        let mut buf = Buffer::empty(area);
        app.render(area, &mut buf);

        let row = (area.top()..area.bottom())
            .find(|&y| buf.cell((0, y)).is_some_and(|cell| cell.fg == FOCUSED))
            .expect("no frame has the focus color");
        (area.left()..area.right())
            .filter_map(|x| buf.cell((x, row)))
            .map(|cell| cell.symbol())
            .collect()
    }
}
