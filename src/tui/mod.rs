//! The chat screen: a view state changed by agent events and keys, and the code that draws it.

mod run;
mod view;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::agent::{Command, Event};

const PAGE_LINES: u16 = 10;

pub use run::run;

#[derive(Debug, PartialEq, Eq)]
pub enum ViewMessage {
    User(String),
    Assistant { text: String, streaming: bool },
    Error(String),
    Interrupted,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Idle,
    Streaming,
}

#[derive(Default)]
pub struct App {
    messages: Vec<ViewMessage>,
    input: String,
    status: Status,
    /// Lines the chat is scrolled back from the bottom. 0 follows the newest text.
    scroll_back: u16,
    should_quit: bool,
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
            Event::TurnDone { .. } => self.finish_answer(),
            Event::TurnFailed(error) => self.fail_turn(&error.to_string()),
            Event::TurnCancelled => self.cancel_answer(),
        }
    }

    /// Returns the command to send to the agent, if the key asks for one.
    pub fn handle_key(&mut self, key: KeyEvent) -> Option<Command> {
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            return self.cancel_turn();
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

    /// The view changes only on `TurnCancelled`: chunks sent before the agent saw `Cancel` are still coming.
    fn cancel_turn(&self) -> Option<Command> {
        (self.status == Status::Streaming).then_some(Command::Cancel)
    }

    fn send_input(&mut self) -> Option<Command> {
        if self.status == Status::Streaming || self.input.is_empty() {
            return None;
        }

        let text = std::mem::take(&mut self.input);
        self.messages.push(ViewMessage::User(text.clone()));
        self.scroll_back = 0;
        self.status = Status::Streaming;
        Some(Command::UserMessage(text))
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

    fn finish_answer(&mut self) {
        if let Some(ViewMessage::Assistant { streaming, .. }) = self.messages.last_mut() {
            *streaming = false;
        }
        self.status = Status::Idle;
    }

    fn fail_turn(&mut self, error: &str) {
        self.end_turn(ViewMessage::Error(error.to_owned()));
    }

    fn cancel_answer(&mut self) {
        self.end_turn(ViewMessage::Interrupted);
    }

    fn end_turn(&mut self, notice: ViewMessage) {
        if let Some(ViewMessage::Assistant {
            streaming: true, ..
        }) = self.messages.last()
        {
            self.messages.pop();
        }
        self.messages.push(notice);
        self.status = Status::Idle;
    }
}
