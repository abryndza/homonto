use homonto::{agent::AgentEvent, tool::ToolResult};
use ratatui::{buffer::Buffer, style::Stylize, text::Line, widgets::Paragraph};

use crate::{
    components::timeline::conversation::{
        entry::{Entry, user_message_lines},
        thinking::Thinking,
        tool_call::ToolCall,
    },
    framework::{Clock, Part},
    ui::{Items, render_in, wrapped},
};

/// What the agent loop's events say happened: the entries, then a footer with what the model
/// thinks about now and the messages that wait to join the conversation. As `Items` the entries
/// come first, in order, and the footer last.
#[derive(Default)]
pub(in crate::components::timeline) struct Conversation {
    entries: Vec<Entry>,
    /// Set while the app waits for the model.
    thinking: Option<Thinking>,
    queued_messages: Vec<String>,
}

impl Conversation {
    /// Returns the first item that changed, as `Items` counts them; every item after it may have
    /// changed too. `None` when nothing that shows changed.
    #[must_use = "a list that shows the conversation has to count the changed items again"]
    pub(in crate::components::timeline) fn handle_agent_event(
        &mut self,
        event: AgentEvent,
    ) -> Option<usize> {
        // A new entry goes where the footer is now, so the footer changes with it.
        let footer = self.entries.len();
        match event {
            AgentEvent::UserMessageSent(text) => {
                self.entries.push(Entry::UserMessage(text));
                self.thinking = Some(Thinking::default());
                Some(footer)
            }
            AgentEvent::UserMessageQueued(text) => {
                self.queued_messages.push(text);
                Some(footer)
            }
            AgentEvent::QueuedMessagesSent => {
                // After a steer, nothing else says that the response was cancelled.
                let aborted = self.abort_running_tool_calls();
                let messages = self.queued_messages.drain(..);
                self.entries.extend(messages.map(Entry::UserMessage));
                self.thinking = Some(Thinking::default());
                Some(aborted.unwrap_or(footer))
            }
            AgentEvent::ReasoningSummaryPartStarted => {
                self.thinking.get_or_insert_default().start_part();
                Some(footer)
            }
            AgentEvent::ReasoningSummaryChunk(text) => {
                self.thinking.get_or_insert_default().push_chunk(&text);
                Some(footer)
            }
            AgentEvent::TextChunk(text) => {
                self.thinking = None;
                Some(self.push_text(text))
            }
            AgentEvent::ToolCallStarted {
                call_id,
                description,
            } => {
                self.thinking = None;
                self.entries
                    .push(Entry::ToolCall(ToolCall::new(call_id, description)));
                Some(footer)
            }
            AgentEvent::ToolCallFinished { call_id, result } => {
                Some(self.finish_tool_call(&call_id, result).unwrap_or(footer))
            }
            AgentEvent::TurnDone => {
                self.thinking = None;
                Some(footer)
            }
            AgentEvent::TurnCancelled => Some(self.end_turn(Entry::Cancelled)),
            AgentEvent::TurnFailed(error) => Some(self.end_turn(Entry::Error(error.to_string()))),
            // Nothing to show for it yet.
            AgentEvent::Usage(_) => None,
        }
    }

    /// Returns the entry that changed.
    fn push_text(&mut self, chunk: String) -> usize {
        if let Some(Entry::AssistantMessage(text)) = self.entries.last_mut() {
            text.push_str(&chunk);
        } else {
            self.entries.push(Entry::AssistantMessage(chunk));
        }
        self.entries.len() - 1
    }

    /// Returns the entry of the call. `None` when no call has `call_id`.
    fn finish_tool_call(&mut self, call_id: &str, result: ToolResult) -> Option<usize> {
        let newest = tool_calls(&mut self.entries).rfind(|(_, call)| call.call_id() == call_id);
        let finished = newest.map(|(index, call)| {
            call.finish(result);
            index
        });
        // The results go to the model once every call has finished.
        if !tool_calls(&mut self.entries).any(|(_, call)| call.is_running()) {
            self.thinking = Some(Thinking::default());
        }
        finished
    }

    /// Returns the first entry that changed: an aborted call or `last`.
    fn end_turn(&mut self, last: Entry) -> usize {
        self.thinking = None;
        let aborted = self.abort_running_tool_calls();
        self.entries.push(last);
        aborted.unwrap_or(self.entries.len() - 1)
    }

    /// Returns the first call it aborted.
    fn abort_running_tool_calls(&mut self) -> Option<usize> {
        let mut first = None;
        for (index, call) in tool_calls(&mut self.entries) {
            if call.is_running() {
                call.abort();
                first.get_or_insert(index);
            }
        }
        first
    }

    /// A hint while there are no entries, what the model thinks about, then the queued
    /// messages. Each has a blank line after it. Without a clock the spinner stands still, in as
    /// many rows.
    fn footer(&self, width: u16, clock: Option<&mut Clock>) -> Paragraph<'_> {
        let mut lines = Vec::new();
        if self.entries.is_empty() {
            lines.push(Line::from("No messages yet".dark_gray()));
        }
        if let Some(thinking) = &self.thinking {
            lines.push(thinking.line(width, clock));
            lines.push(Line::default());
        }
        if !self.queued_messages.is_empty() {
            lines.push(Line::from("Queued".dark_gray()));
        }
        for text in &self.queued_messages {
            lines.extend(user_message_lines(text));
            lines.push(Line::default());
        }
        wrapped(lines)
    }

    /// Item `index`: an entry, or the footer after the last one.
    fn paragraph(&self, index: usize, width: u16, clock: Option<&mut Clock>) -> Paragraph<'_> {
        match self.entries.get(index) {
            Some(entry) => entry.paragraph(width),
            None => self.footer(width, clock),
        }
    }
}

impl Items for Conversation {
    fn count(&self) -> usize {
        self.entries.len() + 1
    }

    fn rows(&self, index: usize, width: u16) -> usize {
        self.paragraph(index, width, None).line_count(width)
    }

    fn draw(&self, index: usize, part: Part, buf: &mut Buffer, clock: &mut Clock) {
        render_in(
            self.paragraph(index, part.area.width, Some(clock)),
            part,
            buf,
        );
    }
}

/// The tool calls with their indexes in `entries`.
fn tool_calls(entries: &mut [Entry]) -> impl DoubleEndedIterator<Item = (usize, &mut ToolCall)> {
    let entries = entries.iter_mut().enumerate();
    entries.filter_map(|(index, entry)| {
        if let Entry::ToolCall(call) = entry {
            Some((index, call))
        } else {
            None
        }
    })
}

#[cfg(test)]
mod tests {
    use homonto::tool::ToolOutput;

    use super::*;

    #[test]
    fn a_sent_message_changes_its_new_entry_and_the_footer_after_it() {
        let mut conversation = Conversation::default();

        assert_eq!(conversation.handle_agent_event(sent("one")), Some(0));
        assert_eq!(conversation.handle_agent_event(sent("two")), Some(1));
        assert_eq!(conversation.count(), 3);
    }

    #[test]
    fn a_chunk_changes_the_answer_it_grows() {
        let mut conversation = conversation_after([sent("question")]);

        assert_eq!(conversation.handle_agent_event(chunk("The ans")), Some(1));
        assert_eq!(conversation.handle_agent_event(chunk("wer.")), Some(1));
    }

    #[test]
    fn a_finished_tool_call_changes_its_entry() {
        let mut conversation = conversation_after([started("a"), started("b")]);

        assert_eq!(conversation.handle_agent_event(finished("a")), Some(0));
    }

    #[test]
    fn an_unknown_tool_call_changes_only_the_footer() {
        let mut conversation = conversation_after([started("a")]);

        assert_eq!(conversation.handle_agent_event(finished("b")), Some(1));
    }

    #[test]
    fn an_ended_turn_changes_from_the_first_call_it_aborted() {
        let ends = [
            AgentEvent::TurnCancelled,
            AgentEvent::TurnFailed(homonto::provider::ProviderError::StreamClosed),
            AgentEvent::QueuedMessagesSent,
        ];
        for end in ends {
            let mut conversation =
                conversation_after([sent("question"), started("a"), started("b")]);

            assert_eq!(conversation.handle_agent_event(end), Some(1));
        }
    }

    #[test]
    fn an_ended_turn_without_running_calls_changes_from_its_new_entry() {
        let mut conversation = conversation_after([sent("question")]);

        let changed = conversation.handle_agent_event(AgentEvent::TurnCancelled);

        assert_eq!(changed, Some(1));
    }

    #[test]
    fn what_the_model_thinks_and_the_queue_change_only_the_footer() {
        let events = [
            AgentEvent::UserMessageQueued("more".to_owned()),
            AgentEvent::ReasoningSummaryPartStarted,
            AgentEvent::ReasoningSummaryChunk("**Reading**".to_owned()),
            AgentEvent::TurnDone,
        ];
        for event in events {
            let mut conversation = conversation_after([sent("question")]);

            assert_eq!(conversation.handle_agent_event(event), Some(1));
        }
    }

    #[test]
    fn usage_changes_nothing_that_shows() {
        let mut conversation = conversation_after([sent("question")]);

        let usage = AgentEvent::Usage(homonto::provider::Usage::default());

        assert_eq!(conversation.handle_agent_event(usage), None);
    }

    #[expect(
        clippy::let_underscore_must_use,
        reason = "only the conversation the events leave matters here"
    )]
    fn conversation_after(events: impl IntoIterator<Item = AgentEvent>) -> Conversation {
        let mut conversation = Conversation::default();
        for event in events {
            let _ = conversation.handle_agent_event(event);
        }
        conversation
    }

    fn sent(message: &str) -> AgentEvent {
        AgentEvent::UserMessageSent(message.to_owned())
    }

    fn chunk(text: &str) -> AgentEvent {
        AgentEvent::TextChunk(text.to_owned())
    }

    fn started(call_id: &str) -> AgentEvent {
        AgentEvent::ToolCallStarted {
            call_id: call_id.to_owned(),
            description: format!("read {call_id}"),
        }
    }

    fn finished(call_id: &str) -> AgentEvent {
        AgentEvent::ToolCallFinished {
            call_id: call_id.to_owned(),
            result: Ok(ToolOutput("the output".to_owned())),
        }
    }
}
