//! The chat screen: a view state changed by agent events and keys, and the code that draws it.

mod run;
mod title;
mod view;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};

use tokio_util::sync::CancellationToken;

use crate::agent::Event;
use title::reasoning_title;

const PAGE_LINES: u16 = 10;
const WHEEL_LINES: u16 = 3;

pub use run::run;
pub use view::{ChatLayout, draw};

/// A tool call header to draw on the same chat row on the next draw, so a toggle while
/// scrolled back does not move it.
#[derive(Debug, Clone, Copy)]
struct Anchor {
    message: usize,
    /// The header's row from the top of the chat. Negative when it is above the chat.
    row: isize,
}

const SPINNER_FRAMES: [char; 10] = ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'];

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
    /// One part of the model's reasoning summary.
    Reasoning(ReasoningState),
    Error(String),
    Interrupted,
}

impl ViewMessage {
    /// Whether a tool call shows its output; `None` for other messages.
    fn expanded_mut(&mut self) -> Option<&mut bool> {
        match self {
            ViewMessage::ToolCall { expanded, .. } => Some(expanded),
            ViewMessage::User(_)
            | ViewMessage::Assistant { .. }
            | ViewMessage::Reasoning(_)
            | ViewMessage::Error(_)
            | ViewMessage::Interrupted => None,
        }
    }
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

#[derive(Debug, PartialEq, Eq)]
pub enum ReasoningState {
    InProgress,
    /// Holds the title of the part.
    Finished(String),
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
    /// The chat as last drawn, to turn a click into a tool call.
    layout: ChatLayout,
    anchor: Option<Anchor>,
    /// Index into `SPINNER_FRAMES`, moved by `tick`.
    spinner_frame: usize,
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

    /// Takes in what the last draw returned: keeps the scroll the draw used (limited to the
    /// history, or moved to keep an anchored header on its row), drops the anchor, and
    /// remembers where each tool call was drawn.
    pub fn apply_layout(&mut self, layout: ChatLayout) {
        self.scroll_back = layout.scroll_back();
        self.layout = layout;
        self.anchor = None;
    }

    fn anchor(&self) -> Option<Anchor> {
        self.anchor
    }

    /// Moves the spinner of an in-progress reasoning entry to its next frame.
    pub fn tick(&mut self) {
        self.spinner_frame = (self.spinner_frame + 1) % SPINNER_FRAMES.len();
    }

    fn spinner_frame(&self) -> char {
        SPINNER_FRAMES[self.spinner_frame]
    }

    /// Whether the spinner is on screen, so the loop redraws on ticks.
    fn has_reasoning_in_progress(&self) -> bool {
        self.messages.iter().any(is_reasoning_in_progress)
    }

    pub fn should_quit(&self) -> bool {
        self.should_quit
    }

    pub fn apply_event(&mut self, event: Event) {
        match event {
            Event::TextChunk(chunk) => self.append_to_answer(&chunk),
            Event::ReasoningPartStarted => self.start_reasoning(),
            Event::ReasoningPartFinished(text) => self.finish_reasoning(&text),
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

    /// A mouse event. A left press toggles the tool call under the pointer, the wheel scrolls
    /// the chat wherever the pointer is, and the rest is ignored.
    pub fn handle_mouse(&mut self, mouse: MouseEvent) {
        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                self.toggle_tool_call_at(mouse.column, mouse.row);
            }
            MouseEventKind::ScrollUp => self.scroll_up(WHEEL_LINES),
            MouseEventKind::ScrollDown => self.scroll_down(WHEEL_LINES),
            _ => {}
        }
    }

    /// Only a `Done` call has output to show, so other calls ignore the click.
    fn toggle_tool_call_at(&mut self, column: u16, row: u16) {
        let Some(index) = self.layout.tool_call_at(column, row) else {
            return;
        };
        if let Some(ViewMessage::ToolCall {
            state: ToolState::Done(_),
            expanded,
            ..
        }) = self.messages.get_mut(index)
        {
            *expanded = !*expanded;
            self.anchor_header(index);
        }
    }

    /// At the bottom the view follows the newest text, so nothing is anchored.
    fn anchor_header(&mut self, message: usize) {
        if self.scroll_back == 0 {
            return;
        }
        self.anchor = self
            .layout
            .header_row(message)
            .map(|row| Anchor { message, row });
    }

    /// Expands every tool call if any is collapsed, otherwise collapses every one.
    fn toggle_all_tool_calls(&mut self) {
        let tool_calls: Vec<&mut bool> = self
            .messages
            .iter_mut()
            .filter_map(ViewMessage::expanded_mut)
            .collect();
        let any_collapsed = tool_calls.iter().any(|expanded| !**expanded);
        for expanded in tool_calls {
            *expanded = any_collapsed;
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

    fn start_reasoning(&mut self) {
        self.close_answer();
        self.messages
            .push(ViewMessage::Reasoning(ReasoningState::InProgress));
    }

    fn finish_reasoning(&mut self, text: &str) {
        let in_progress = self
            .messages
            .iter_mut()
            .rev()
            .find(|message| is_reasoning_in_progress(message));
        if let Some(message) = in_progress {
            *message = ViewMessage::Reasoning(ReasoningState::Finished(reasoning_title(text)));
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

    fn remove_unfinished_reasoning(&mut self) {
        self.messages
            .retain(|message| !is_reasoning_in_progress(message));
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
        self.remove_unfinished_reasoning();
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

fn is_reasoning_in_progress(message: &ViewMessage) -> bool {
    matches!(message, ViewMessage::Reasoning(ReasoningState::InProgress))
}
