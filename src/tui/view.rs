//! Draws the `App`. Only reads the state.

use std::ops::Range;

use ratatui::{
    Frame,
    layout::{Constraint, Layout, Position, Rect},
    style::{Color, Style},
    text::{Line, Span, Text},
    widgets::{Block, Paragraph, Wrap},
};

use super::{Anchor, App, ReasoningState, Status, ToolState, ViewMessage};

/// Where the chat was drawn, so the scroll can be limited and a click can find a tool call.
#[derive(Debug, Default, Clone)]
pub struct ChatLayout {
    area: Rect,
    /// The first wrapped line drawn. Never past `max_scroll_back`.
    top: u16,
    max_scroll_back: u16,
    tool_calls: Vec<ToolCallLines>,
}

/// The wrapped lines one tool call takes: its header and detail, not the blank separator.
#[derive(Debug, Clone)]
struct ToolCallLines {
    message: usize,
    wrapped: Range<usize>,
}

/// The chat lines, the wrapped lines each tool call takes, and the number of wrapped lines.
struct ChatText {
    text: Text<'static>,
    tool_calls: Vec<ToolCallLines>,
    wrapped_lines: usize,
}

impl ChatLayout {
    /// How many lines back from the bottom the chat was drawn.
    pub(super) fn scroll_back(&self) -> u16 {
        self.max_scroll_back - self.top
    }

    /// The row of a tool call's header from the top of the chat, negative when it is above.
    pub(super) fn header_row(&self, message: usize) -> Option<isize> {
        Some(signed(header_line(&self.tool_calls, message)?) - signed(usize::from(self.top)))
    }

    /// The message index of the tool call drawn on this screen cell, if there is one.
    pub(super) fn tool_call_at(&self, column: u16, row: u16) -> Option<usize> {
        if !self.area.contains(Position::new(column, row)) {
            return None;
        }
        let line = usize::from(row - self.area.y) + usize::from(self.top);
        self.tool_calls
            .iter()
            .find(|tool_call| tool_call.wrapped.contains(&line))
            .map(|tool_call| tool_call.message)
    }
}

pub fn draw(frame: &mut Frame, app: &App) -> ChatLayout {
    let [chat, input, status] = Layout::vertical([
        Constraint::Min(1),
        Constraint::Length(3),
        Constraint::Length(1),
    ])
    .areas(frame.area());

    let ChatText {
        text,
        tool_calls,
        wrapped_lines,
    } = chat_text(app, chat.width);
    let wrapped_lines = u16::try_from(wrapped_lines).unwrap_or(u16::MAX);
    let max_scroll_back = wrapped_lines.saturating_sub(chat.height);
    let top = app
        .anchor()
        .and_then(|anchor| anchored_top(anchor, &tool_calls, max_scroll_back))
        .unwrap_or_else(|| max_scroll_back - app.scroll_back().min(max_scroll_back));

    let history = Paragraph::new(text).wrap(CHAT_WRAP);
    frame.render_widget(history.scroll((top, 0)), chat);
    draw_input(frame, app.input(), input);
    frame.render_widget(Paragraph::new(status_text(app.status())), status);

    ChatLayout {
        area: chat,
        top,
        max_scroll_back,
        tool_calls,
    }
}

/// The top line that puts the anchored header back on its row, kept inside the history.
fn anchored_top(anchor: Anchor, tool_calls: &[ToolCallLines], max_scroll_back: u16) -> Option<u16> {
    let top = (signed(header_line(tool_calls, anchor.message)?) - anchor.row).max(0);
    Some(u16::try_from(top).unwrap_or(u16::MAX).min(max_scroll_back))
}

/// The wrapped line a tool call's header starts on.
fn header_line(tool_calls: &[ToolCallLines], message: usize) -> Option<usize> {
    tool_calls
        .iter()
        .find(|tool_call| tool_call.message == message)
        .map(|tool_call| tool_call.wrapped.start)
}

fn signed(line: usize) -> isize {
    isize::try_from(line).unwrap_or(isize::MAX)
}

const CHAT_WRAP: Wrap = Wrap { trim: false };

/// How many screen lines one line takes once the chat wraps it.
fn wrapped_height(line: &Line, width: u16) -> usize {
    Paragraph::new(line.clone())
        .wrap(CHAT_WRAP)
        .line_count(width)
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

fn chat_text(app: &App, width: u16) -> ChatText {
    let mut lines = Vec::new();
    let mut tool_calls = Vec::new();
    let mut wrapped = 0;

    for (index, message) in app.messages().iter().enumerate() {
        let start = wrapped;
        for line in message_lines(message, app.spinner_frame()) {
            wrapped += wrapped_height(&line, width);
            lines.push(line);
        }
        if matches!(message, ViewMessage::ToolCall { .. }) {
            tool_calls.push(ToolCallLines {
                message: index,
                wrapped: start..wrapped,
            });
        }
        let separator = Line::default();
        wrapped += wrapped_height(&separator, width);
        lines.push(separator);
    }

    ChatText {
        text: Text::from(lines),
        tool_calls,
        wrapped_lines: wrapped,
    }
}

fn message_lines(message: &ViewMessage, spinner_frame: char) -> Vec<Line<'static>> {
    match message {
        ViewMessage::User(text) => vec![Line::styled(
            format!("> {}", printable(text)),
            Style::new().fg(Color::Cyan),
        )],
        ViewMessage::Assistant { text, .. } => printable(text)
            .lines()
            .map(|line| Line::from(line.to_owned()))
            .collect(),
        ViewMessage::ToolCall {
            description,
            state,
            expanded,
            ..
        } => tool_call_lines(description, state, *expanded),
        ViewMessage::Reasoning(state) => vec![reasoning_line(state, spinner_frame)],
        ViewMessage::Error(text) => vec![Line::styled(
            format!("error: {}", printable(text)),
            Style::new().fg(Color::Red),
        )],
        ViewMessage::Interrupted => vec![Line::styled(
            "interrupted by user",
            Style::new().fg(Color::Red),
        )],
    }
}

fn reasoning_line(state: &ReasoningState, spinner_frame: char) -> Line<'static> {
    let text = match state {
        ReasoningState::InProgress => format!("{spinner_frame} thinking"),
        ReasoningState::Finished(title) => format!("• {}", printable(title)),
    };
    Line::styled(text, Style::new().fg(Color::DarkGray))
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
