//! The chat screen: a view state changed by agent events and keys, and the code that draws it.

use crossterm::event::{KeyCode, KeyEvent};

use crate::agent::{Command, Event};

#[derive(Debug, PartialEq, Eq)]
pub enum ViewMessage {
    User(String),
    Assistant { text: String, streaming: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Idle,
    Streaming,
}

pub struct App {
    messages: Vec<ViewMessage>,
    input: String,
    status: Status,
    should_quit: bool,
}

impl App {
    pub fn new() -> Self {
        Self {
            messages: Vec::new(),
            input: String::new(),
            status: Status::Idle,
            should_quit: false,
        }
    }

    pub fn messages(&self) -> &[ViewMessage] {
        &self.messages
    }

    pub fn input(&self) -> &str {
        &self.input
    }

    pub fn status(&self) -> Status {
        self.status
    }

    pub fn should_quit(&self) -> bool {
        self.should_quit
    }

    pub fn apply_event(&mut self, event: Event) {
        match event {
            Event::TextChunk(chunk) => self.append_to_answer(&chunk),
            Event::TurnDone { .. } => self.finish_answer(),
        }
    }

    /// Returns the command to send to the agent, if the key asks for one.
    pub fn handle_key(&mut self, key: KeyEvent) -> Option<Command> {
        match key.code {
            KeyCode::Char(character) => self.input.push(character),
            KeyCode::Backspace => {
                self.input.pop();
            }
            KeyCode::Enter => return self.send_input(),
            KeyCode::Esc => self.should_quit = true,
            _ => {}
        }

        None
    }

    fn send_input(&mut self) -> Option<Command> {
        if self.status == Status::Streaming || self.input.is_empty() {
            return None;
        }

        let text = std::mem::take(&mut self.input);
        self.messages.push(ViewMessage::User(text.clone()));
        self.status = Status::Streaming;
        Some(Command::UserMessage(text))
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
}
