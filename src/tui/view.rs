//! Draws the `App`. Only reads the state.

use ratatui::{
    Frame,
    layout::{Constraint, Layout, Position, Rect},
    style::{Color, Style},
    text::{Line, Span, Text},
    widgets::{Block, Paragraph, Wrap},
};

use super::{App, Status, ToolState, ViewMessage};

/// Returns how many lines the chat can be scrolled back, so the caller can limit the scroll.
pub fn draw(frame: &mut Frame, app: &App) -> u16 {
    let [chat, input, status] = Layout::vertical([
        Constraint::Min(1),
        Constraint::Length(3),
        Constraint::Length(1),
    ])
    .areas(frame.area());

    let history = Paragraph::new(chat_text(app)).wrap(Wrap { trim: false });
    let wrapped_lines = u16::try_from(history.line_count(chat.width)).unwrap_or(u16::MAX);
    let max_scroll_back = wrapped_lines.saturating_sub(chat.height);
    let top = max_scroll_back - app.scroll_back().min(max_scroll_back);

    frame.render_widget(history.scroll((top, 0)), chat);
    draw_input(frame, app.input(), input);
    frame.render_widget(Paragraph::new(status_text(app.status())), status);

    max_scroll_back
}

/// Shows the end of the input, so the text being typed stays visible, and puts the cursor after it.
fn draw_input(frame: &mut Frame, input: &str, area: Rect) {
    let block = Block::bordered();
    let inner = block.inner(area);
    let line = Line::from(printable(input));
    let width = u16::try_from(line.width()).unwrap_or(u16::MAX);
    // One column stays free for the cursor.
    let hidden = width.saturating_sub(inner.width.saturating_sub(1));

    frame.render_widget(Paragraph::new(line).block(block).scroll((0, hidden)), area);
    frame.set_cursor_position(Position::new(inner.x + width - hidden, inner.y));
}

/// Tabs become spaces and other control characters are dropped, so model output
/// cannot break the line count or send escape sequences to the terminal.
/// Newlines stay: they split the text into lines.
fn printable(text: &str) -> String {
    text.chars()
        .filter_map(|character| match character {
            '\t' => Some(' '),
            '\n' => Some('\n'),
            _ if character.is_control() => None,
            _ => Some(character),
        })
        .collect()
}

fn chat_text(app: &App) -> Text<'_> {
    let mut lines = Vec::new();

    for message in app.messages() {
        match message {
            ViewMessage::User(text) => lines.push(Line::styled(
                format!("> {}", printable(text)),
                Style::new().fg(Color::Cyan),
            )),
            ViewMessage::Assistant { text, .. } => {
                lines.extend(
                    printable(text)
                        .lines()
                        .map(|line| Line::from(line.to_owned())),
                );
            }
            ViewMessage::ToolCall {
                description,
                state,
                expanded,
                ..
            } => lines.extend(tool_call_lines(description, state, *expanded)),
            ViewMessage::Error(text) => lines.push(Line::styled(
                format!("error: {}", printable(text)),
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

fn tool_call_lines<'a>(description: &str, state: &ToolState, expanded: bool) -> Vec<Line<'a>> {
    let (dot_color, detail) = match state {
        ToolState::Running => (Color::Yellow, Vec::new()),
        ToolState::Done(output) if expanded => (Color::Green, output_lines(output)),
        ToolState::Done(output) => (
            Color::Green,
            vec![Line::styled(
                format!("  {} lines", output.lines().count()),
                Style::new().fg(Color::DarkGray),
            )],
        ),
        ToolState::Failed(error) => (
            Color::Red,
            vec![Line::styled(
                format!("  {}", printable(error)),
                Style::new().fg(Color::Red),
            )],
        ),
        ToolState::Aborted => (
            Color::DarkGray,
            vec![Line::styled("  aborted", Style::new().fg(Color::DarkGray))],
        ),
    };

    let mut lines = vec![Line::from(vec![
        Span::styled("●", Style::new().fg(dot_color)),
        Span::raw(format!(" {}", printable(description))),
    ])];
    lines.extend(detail);
    lines
}

fn output_lines<'a>(output: &str) -> Vec<Line<'a>> {
    printable(output)
        .lines()
        .map(|line| Line::from(format!("  {line}")))
        .collect()
}

fn status_text(status: Status) -> &'static str {
    match status {
        Status::Idle => "idle - Enter sends, Ctrl+O toggles tool output, Up/Down scroll, Esc quits",
        Status::Streaming => {
            "streaming - Ctrl+C interrupts, Ctrl+O toggles tool output, Up/Down scroll, Esc quits"
        }
    }
}
