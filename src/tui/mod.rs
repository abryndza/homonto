//! The chat screen: a view state changed by agent events and keys, and the code that draws it.

mod run;
mod view;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseEvent, MouseEventKind};

use tokio_util::sync::CancellationToken;

use crate::agent::Event;

const PAGE_LINES: u16 = 10;
const WHEEL_LINES: u16 = 3;

pub use run::run;
pub use view::draw;

#[derive(Debug, PartialEq, Eq)]
pub enum ViewMessage {
    User(String),
    Assistant {
        text: String,
        streaming: bool,
    },
    ToolCall {
        call_id: String,
        description: String,
        state: ToolState,
        /// Whether a `Done` call shows its output. New calls start collapsed.
        expanded: bool,
    },
    Error(String),
    Interrupted,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ToolState {
    Running,
    /// Holds the output of the tool.
    Done(String),
    /// Holds the error text.
    Failed(String),
    Aborted,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Idle,
    Streaming,
}

/// A turn the user started: the loop runs it with this token, and Ctrl+C cancels the token.
#[derive(Debug)]
pub struct NewTurn {
    pub user_message: String,
    pub cancel: CancellationToken,
}

#[derive(Default)]
pub struct App {
    messages: Vec<ViewMessage>,
    input: String,
    status: Status,
    /// Lines the chat is scrolled back from the bottom. 0 follows the newest text.
    scroll_back: u16,
    should_quit: bool,
    /// The token of the running turn.
    cancel: Option<CancellationToken>,
}

/// Ctrl and Alt make a shortcut, not text. Shift only changes the letter.
fn has_chord_modifier(key: KeyEvent) -> bool {
    key.modifiers
        .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
}

impl App {
    pub fn messages(&self) -> &[ViewMessage] {
        &self.messages
    }

    pub fn input(&self) -> &str {
        &self.input
    }

    pub fn status(&self) -> Status {
        self.status
    }

    pub fn scroll_back(&self) -> u16 {
        self.scroll_back
    }

    /// Keeps the scroll inside the history. The drawing knows how many lines there are.
    pub fn limit_scroll(&mut self, max_scroll_back: u16) {
        self.scroll_back = self.scroll_back.min(max_scroll_back);
    }

    pub fn should_quit(&self) -> bool {
        self.should_quit
    }

    pub fn apply_event(&mut self, event: Event) {
        match event {
            Event::TextChunk(chunk) => self.append_to_answer(&chunk),
            Event::ToolStarted {
                call_id,
                description,
            } => self.start_tool_call(call_id, description),
            Event::ToolFinished { call_id, result } => self.finish_tool_call(&call_id, result),
            Event::TurnDone { .. } => self.finish_answer(),
            Event::TurnFailed(error) => self.fail_turn(&error.to_string()),
            Event::TurnCancelled => self.cancel_answer(),
        }
    }

    /// Returns the turn to start, if the key starts one.
    pub fn handle_key(&mut self, key: KeyEvent) -> Option<NewTurn> {
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            self.cancel_turn();
            return None;
        }
        if key.code == KeyCode::Char('o') && key.modifiers.contains(KeyModifiers::CONTROL) {
            self.toggle_all_tool_calls();
            return None;
        }

        match key.code {
            KeyCode::Char(character) if !has_chord_modifier(key) => self.input.push(character),
            KeyCode::Backspace => {
                self.input.pop();
            }
            KeyCode::Enter => return self.send_input(),
            KeyCode::Up => self.scroll_up(1),
            KeyCode::Down => self.scroll_down(1),
            KeyCode::PageUp => self.scroll_up(PAGE_LINES),
            KeyCode::PageDown => self.scroll_down(PAGE_LINES),
            KeyCode::Esc => self.should_quit = true,
            _ => {}
        }

        None
    }

    /// The view changes only on `TurnCancelled`: chunks sent before the agent saw the cancel
    /// are still coming.
    fn cancel_turn(&self) {
        if let Some(cancel) = &self.cancel {
            cancel.cancel();
        }
    }

    fn send_input(&mut self) -> Option<NewTurn> {
        if self.status == Status::Streaming || self.input.is_empty() {
            return None;
        }

        let text = std::mem::take(&mut self.input);
        self.messages.push(ViewMessage::User(text.clone()));
        self.scroll_back = 0;
        self.status = Status::Streaming;
        let cancel = CancellationToken::new();
        self.cancel = Some(cancel.clone());
        Some(NewTurn {
            user_message: text,
            cancel,
        })
    }

    /// A mouse event. The wheel scrolls the chat wherever the pointer is; the rest is ignored.
    pub fn handle_mouse(&mut self, mouse: MouseEvent) {
        match mouse.kind {
            MouseEventKind::ScrollUp => self.scroll_up(WHEEL_LINES),
            MouseEventKind::ScrollDown => self.scroll_down(WHEEL_LINES),
            _ => {}
        }
    }

    /// Expands every tool call if any is collapsed, otherwise collapses every one.
    fn toggle_all_tool_calls(&mut self) {
        let any_collapsed = self.messages.iter().any(|message| {
            matches!(
                message,
                ViewMessage::ToolCall {
                    expanded: false,
                    ..
                }
            )
        });
        for message in &mut self.messages {
            if let ViewMessage::ToolCall { expanded, .. } = message {
                *expanded = any_collapsed;
            }
        }
    }

    fn scroll_up(&mut self, lines: u16) {
        self.scroll_back = self.scroll_back.saturating_add(lines);
    }

    fn scroll_down(&mut self, lines: u16) {
        self.scroll_back = self.scroll_back.saturating_sub(lines);
    }

    fn append_to_answer(&mut self, chunk: &str) {
        match self.messages.last_mut() {
            Some(ViewMessage::Assistant {
                text,
                streaming: true,
            }) => text.push_str(chunk),
            _ => self.messages.push(ViewMessage::Assistant {
                text: chunk.to_owned(),
                streaming: true,
            }),
        }
    }

    fn start_tool_call(&mut self, call_id: String, description: String) {
        self.close_answer();
        self.messages.push(ViewMessage::ToolCall {
            call_id,
            description,
            state: ToolState::Running,
            expanded: false,
        });
    }

    fn finish_tool_call(&mut self, finished_id: &str, result: Result<String, String>) {
        let found = self.messages.iter_mut().find_map(|message| match message {
            ViewMessage::ToolCall { call_id, state, .. } if call_id == finished_id => Some(state),
            _ => None,
        });
        if let Some(state) = found {
            *state = match result {
                Ok(output) => ToolState::Done(output),
                Err(error) => ToolState::Failed(error),
            };
        }
    }

    fn close_answer(&mut self) {
        if let Some(ViewMessage::Assistant { streaming, .. }) = self.messages.last_mut() {
            *streaming = false;
        }
    }

    fn abort_running_tool_calls(&mut self) {
        for message in &mut self.messages {
            if let ViewMessage::ToolCall { state, .. } = message
                && *state == ToolState::Running
            {
                *state = ToolState::Aborted;
            }
        }
    }

    fn finish_answer(&mut self) {
        self.close_answer();
        self.go_idle();
    }

    fn fail_turn(&mut self, error: &str) {
        self.end_turn(ViewMessage::Error(error.to_owned()));
    }

    fn cancel_answer(&mut self) {
        self.end_turn(ViewMessage::Interrupted);
    }

    fn end_turn(&mut self, notice: ViewMessage) {
        self.abort_running_tool_calls();
        if let Some(ViewMessage::Assistant {
            streaming: true, ..
        }) = self.messages.last()
        {
            self.messages.pop();
        }
        self.messages.push(notice);
        self.go_idle();
    }

    fn go_idle(&mut self) {
        self.status = Status::Idle;
        self.cancel = None;
    }
}
