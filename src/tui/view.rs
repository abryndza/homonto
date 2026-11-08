//! Draws the `App`. Only reads the state.

use ratatui::{
    Frame,
    layout::{Constraint, Layout},
    style::{Color, Style},
    text::{Line, Text},
    widgets::{Block, Paragraph, Wrap},
};

use super::{App, Status, ViewMessage};

pub(super) fn draw(frame: &mut Frame, app: &App) {
    let [chat, input, status] = Layout::vertical([
        Constraint::Min(1),
        Constraint::Length(3),
        Constraint::Length(1),
    ])
    .areas(frame.area());

    frame.render_widget(
        Paragraph::new(chat_text(app)).wrap(Wrap { trim: false }),
        chat,
    );
    frame.render_widget(Paragraph::new(app.input()).block(Block::bordered()), input);
    frame.render_widget(Paragraph::new(status_text(app.status())), status);
}

fn chat_text(app: &App) -> Text<'_> {
    let mut lines = Vec::new();

    for message in app.messages() {
        match message {
            ViewMessage::User(text) => lines.push(Line::styled(
                format!("> {text}"),
                Style::new().fg(Color::Cyan),
            )),
            ViewMessage::Assistant { text, .. } => lines.extend(text.lines().map(Line::from)),
            ViewMessage::Error(text) => lines.push(Line::styled(
                format!("error: {text}"),
                Style::new().fg(Color::Red),
            )),
            ViewMessage::Interrupted => lines.push(Line::styled(
                "interrupted by user",
                Style::new().fg(Color::Red),
            )),
        }
        lines.push(Line::default());
    }

    Text::from(lines)
}

fn status_text(status: Status) -> &'static str {
    match status {
        Status::Idle => "idle - Enter sends, Esc quits",
        Status::Streaming => "streaming - Ctrl+C interrupts, Esc quits",
    }
}
