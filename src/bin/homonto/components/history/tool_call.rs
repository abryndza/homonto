use std::borrow::Cow;

use homonto::tool::ToolResult;
use ratatui::{
    style::{Style, Stylize},
    text::{Line, Span},
};

const ABORTED: &str = " aborted";

/// A tool call as the history shows it: a dot with the color of its state, then what it does.
pub(super) struct ToolCall {
    call_id: String,
    description: String,
    state: State,
}

enum State {
    Running,
    Done,
    Failed(String),
    Aborted,
}

impl ToolCall {
    pub(super) fn new(call_id: String, description: String) -> Self {
        Self {
            call_id,
            description,
            state: State::Running,
        }
    }

    pub(super) fn call_id(&self) -> &str {
        &self.call_id
    }

    pub(super) fn is_running(&self) -> bool {
        matches!(self.state, State::Running)
    }

    pub(super) fn finish(&mut self, result: ToolResult) {
        self.state = match result {
            Ok(_) => State::Done,
            Err(error) => State::Failed(error.to_string()),
        };
    }

    pub(super) fn abort(&mut self) {
        self.state = State::Aborted;
    }

    /// The description takes one row of `width` columns.
    pub(super) fn lines(&self, width: u16) -> Vec<Line<'_>> {
        let (dot, mark, error) = match &self.state {
            State::Running => ("● ".dark_gray(), "", ""),
            State::Done => ("● ".green(), "", ""),
            State::Failed(error) => ("● ".red(), "", error.as_str()),
            State::Aborted => ("● ".dark_gray(), ABORTED, ""),
        };

        let free = usize::from(width).saturating_sub(dot.width() + mark.len());
        let description = one_row(&self.description, free);
        let first = Line::from(vec![dot, description.into(), mark.dark_gray()]);

        let error = error
            .lines()
            .map(|line| Line::from(vec!["  ".into(), line.red()]));
        [first].into_iter().chain(error).collect()
    }
}

/// The first line of `text`, cut to `width` columns. A `…` at the end says that there is more.
fn one_row(text: &str, width: usize) -> Cow<'_, str> {
    let line = text.lines().next().unwrap_or_default();
    if line.len() == text.len() && Span::raw(line).width() <= width {
        return line.into();
    }

    let mut columns = 1; // the `…`
    let mut row: String = Span::raw(line)
        .styled_graphemes(Style::default())
        .map(|grapheme| grapheme.symbol)
        .take_while(|symbol| {
            columns += Span::raw(*symbol).width();
            columns <= width
        })
        .collect();
    row.push('…');
    row.into()
}
