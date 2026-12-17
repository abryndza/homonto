use std::time::{Duration, Instant};

use homonto::tool::ToolResult;
use ratatui::{
    style::Stylize,
    text::{Line, Span},
};

use crate::{
    components::timeline::{one_row::one_row, spinner::spinner},
    kit::Clock,
};

const ABORTED: &str = " aborted";
/// A short call ends before its time shows, so the row doesn't flicker.
const TIME_SHOWN_AFTER: Duration = Duration::from_secs(1);

/// A tool call as the timeline shows it: a spinner while it runs, then a dot with the color of how
/// it ended, and what it does.
pub(super) struct ToolCall {
    call_id: String,
    description: String,
    state: State,
}

enum State {
    Running { started: Instant },
    Done,
    Failed(String),
    Aborted,
}

impl ToolCall {
    pub(super) fn new(call_id: String, description: String, started: Instant) -> Self {
        Self {
            call_id,
            description,
            state: State::Running { started },
        }
    }

    pub(super) fn call_id(&self) -> &str {
        &self.call_id
    }

    pub(super) fn is_running(&self) -> bool {
        matches!(self.state, State::Running { .. })
    }

    pub(super) fn finish(&mut self, result: ToolResult) {
        self.state = match result {
            Ok(_) => State::Done,
            Err(error) => State::Failed(error.short_message()),
        };
    }

    pub(super) fn abort(&mut self) {
        self.state = State::Aborted;
    }

    /// The description takes one row of `width` columns. Without a clock the time doesn't show.
    pub(super) fn lines(&self, width: u16, clock: Option<&mut Clock>) -> Vec<Line<'_>> {
        let (marker, suffix, error) = match &self.state {
            State::Running { started } => {
                let (spinner, time) = running(*started, usize::from(width), clock);
                (spinner, time, "")
            }
            State::Done => ("●".green(), Span::default(), ""),
            State::Failed(error) => ("●".red(), Span::default(), error.as_str()),
            State::Aborted => ("●".dark_gray(), ABORTED.dark_gray(), ""),
        };

        let free = usize::from(width).saturating_sub(marker.width() + 1 + suffix.width());
        let description = one_row(&self.description, free);
        let first = Line::from(vec![marker, " ".into(), description.into(), suffix]);

        let error = error
            .lines()
            .map(|line| Line::from(vec!["  ".into(), line.red()]));
        [first].into_iter().chain(error).collect()
    }
}

/// The spinner of a running call and, when it has run long enough and one column of the
/// description still fits next to it, how long it has run.
fn running(
    started: Instant,
    width: usize,
    clock: Option<&mut Clock>,
) -> (Span<'static>, Span<'static>) {
    let now = clock.as_deref().map(Clock::now);
    let marker = spinner(clock).yellow();

    let room = width.saturating_sub(marker.width() + 1 + 1);
    let time = now.and_then(|now| running_time(started, now));
    let time = time.filter(|time| time.width() <= room);
    (marker, time.unwrap_or_default())
}

fn running_time(started: Instant, now: Instant) -> Option<Span<'static>> {
    let elapsed = now.saturating_duration_since(started);
    let shown = elapsed >= TIME_SHOWN_AFTER;
    shown.then(|| format!("  {}s", elapsed.as_secs()).dark_gray())
}
