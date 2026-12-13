//! What the history holds and how it changes. How it looks is up to `HistoryView`.

use std::{collections::VecDeque, time::Instant};

use homonto::{agent::AgentEvent, provider::ProviderError};
use ratatui::{
    buffer::Buffer,
    layout::{Position, Rect},
    widgets::Widget,
};

use crate::components::history::{banner::Banner, entry::Entry, view::HistoryView};

/// The banner, the conversation, then the messages that wait to join it.
#[derive(Default)]
pub(crate) struct History {
    banner: Banner,
    entries: Vec<Entry>,
    queued_messages: VecDeque<String>,
    turn: Turn,
}

#[derive(Default, PartialEq, Eq)]
enum Turn {
    #[default]
    Idle,
    Running,
    /// Failed while messages were queued. The agent loop doesn't say if the turn goes on:
    /// it does when `QueuedMessagesSent` comes next.
    Failed,
}

impl History {
    /// The message starts a turn, or waits in the queue if one is running.
    pub(crate) fn push_user_message(&mut self, text: String) {
        if self.turn == Turn::Idle {
            self.entries.push(Entry::UserMessage(text));
            self.turn = Turn::Running;
        } else {
            self.queued_messages.push_back(text);
        }
    }

    pub(crate) fn handle_agent_event(&mut self, event: AgentEvent) {
        if self.turn == Turn::Failed && !matches!(event, AgentEvent::QueuedMessagesSent(_)) {
            self.end_turn();
        }

        match event {
            AgentEvent::TextChunk(text) => self.push_text(text),
            AgentEvent::QueuedMessagesSent(messages) => self.join_queued_messages(messages),
            AgentEvent::TurnDone => self.end_turn(),
            AgentEvent::TurnCancelled => {
                self.entries.push(Entry::Cancelled);
                self.end_turn();
            }
            AgentEvent::TurnFailed(error) => self.fail_turn(&error),
            // Not shown yet.
            AgentEvent::ReasoningSummaryChunk(_) | AgentEvent::Usage(_) => {}
        }
    }

    fn push_text(&mut self, chunk: String) {
        if let Some(Entry::AssistantMessage(text)) = self.entries.last_mut() {
            text.push_str(&chunk);
        } else {
            self.entries.push(Entry::AssistantMessage(chunk));
        }
    }

    fn join_queued_messages(&mut self, messages: Vec<String>) {
        for text in messages {
            self.queued_messages.pop_front();
            self.entries.push(Entry::UserMessage(text));
        }
        self.turn = Turn::Running;
    }

    fn fail_turn(&mut self, error: &ProviderError) {
        self.entries.push(Entry::Error(error.to_string()));
        self.turn = if self.queued_messages.is_empty() {
            Turn::Idle
        } else {
            Turn::Failed
        };
    }

    /// The agent loop ends a turn only when its queue is empty. A message that still waits
    /// here was sent before the end of the turn reached us, so it starts the next one.
    fn end_turn(&mut self) {
        self.turn = Turn::Idle;
        if let Some(text) = self.queued_messages.pop_front() {
            self.push_user_message(text);
        }
    }

    /// `area` is where the history was last drawn. A click on the banner horse plays one of
    /// its animations.
    pub(crate) fn click(&mut self, position: Position, area: Rect, now: Instant) {
        let horse = self.view().horse_area(area);
        if horse.is_some_and(|horse| horse.contains(position)) {
            self.banner.play_random(now);
        }
    }

    pub(crate) fn advance_animations(&mut self, now: Instant) {
        self.banner.advance(now);
    }

    pub(crate) fn is_animating(&self) -> bool {
        self.banner.is_playing()
    }

    fn view(&self) -> HistoryView<'_> {
        HistoryView {
            banner: &self.banner,
            entries: &self.entries,
            queued_messages: &self.queued_messages,
        }
    }
}

impl Widget for &History {
    fn render(self, area: Rect, buf: &mut Buffer) {
        self.view().render(area, buf);
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::test_support::render_to_text;

    /// Not at the top left corner, so a click has to count from where the history is.
    const AREA: Rect = Rect::new(5, 2, 60, 12);
    const HORSE: Position = Position::new(11, 5);

    #[test]
    fn clicking_the_horse_plays_an_animation_until_it_ends() {
        let mut history = History::default();
        let now = Instant::now();

        history.click(HORSE, AREA, now);
        assert!(history.is_animating());

        history.advance_animations(now + Duration::from_secs(5));
        assert!(!history.is_animating());
    }

    #[test]
    fn clicking_where_the_horse_was_does_nothing_after_it_scrolled_away() {
        let mut history = History::default();
        for number in 0..10 {
            push(&mut history, &format!("message {number}"));
        }

        history.click(HORSE, AREA, Instant::now());

        assert!(!history.is_animating());
    }

    #[test]
    fn answer_grows_with_each_chunk() {
        let mut history = History::default();
        push(&mut history, "question");

        history.handle_agent_event(chunk("The ans"));
        history.handle_agent_event(chunk("wer."));

        assert_in_order(&history, &["› question", "The answer."]);
    }

    #[test]
    fn each_turn_has_its_own_answer() {
        let mut history = History::default();
        push(&mut history, "first question");
        history.handle_agent_event(chunk("First answer."));
        history.handle_agent_event(AgentEvent::TurnDone);

        push(&mut history, "second question");
        history.handle_agent_event(chunk("Second answer."));

        assert_in_order(
            &history,
            &[
                "› first question",
                "First answer.",
                "› second question",
                "Second answer.",
            ],
        );
        assert!(!render(&history).contains("Queued"));
    }

    #[test]
    fn message_sent_during_a_turn_waits_below_the_answer() {
        let mut history = History::default();
        push(&mut history, "question");
        history.handle_agent_event(chunk("The ans"));

        push(&mut history, "one more thing");
        history.handle_agent_event(chunk("wer."));

        assert_in_order(
            &history,
            &["› question", "The answer.", "Queued", "› one more thing"],
        );
    }

    #[test]
    fn queued_message_joins_the_conversation_when_it_is_sent() {
        let mut history = History::default();
        push(&mut history, "question");
        history.handle_agent_event(chunk("The answer."));
        push(&mut history, "one more thing");

        history.handle_agent_event(sent("one more thing"));
        history.handle_agent_event(chunk("Sure."));

        assert_in_order(
            &history,
            &["› question", "The answer.", "› one more thing", "Sure."],
        );
        assert!(!render(&history).contains("Queued"));
    }

    #[test]
    fn message_that_crossed_with_the_end_of_a_turn_starts_the_next_one() {
        let mut history = History::default();
        push(&mut history, "question");
        history.handle_agent_event(chunk("The answer."));
        push(&mut history, "next question");

        history.handle_agent_event(AgentEvent::TurnDone);
        history.handle_agent_event(chunk("Next answer."));

        assert_in_order(
            &history,
            &["The answer.", "› next question", "Next answer."],
        );
        assert!(!render(&history).contains("Queued"));
    }

    #[test]
    fn failed_turn_shows_the_error() {
        let mut history = History::default();
        push(&mut history, "question");

        history.handle_agent_event(failed());
        push(&mut history, "again");

        assert_in_order(&history, &["› question", "stream ended", "› again"]);
        assert!(!render(&history).contains("Queued"));
    }

    #[test]
    fn failed_turn_goes_on_with_the_queued_message() {
        let mut history = History::default();
        push(&mut history, "question");
        push(&mut history, "one more thing");

        history.handle_agent_event(failed());
        history.handle_agent_event(sent("one more thing"));
        history.handle_agent_event(chunk("Sure."));

        assert_in_order(&history, &["stream ended", "› one more thing", "Sure."]);
        assert_eq!(render(&history).matches("one more thing").count(), 1);
    }

    #[test]
    fn message_that_crossed_with_a_failure_starts_the_next_turn() {
        let mut history = History::default();
        push(&mut history, "question");
        push(&mut history, "next question");

        history.handle_agent_event(failed());
        history.handle_agent_event(chunk("Next answer."));

        assert_in_order(
            &history,
            &["stream ended", "› next question", "Next answer."],
        );
        assert!(!render(&history).contains("Queued"));
    }

    #[test]
    fn cancelled_turn_keeps_the_answer_so_far() {
        let mut history = History::default();
        push(&mut history, "question");
        history.handle_agent_event(chunk("The ans"));

        history.handle_agent_event(AgentEvent::TurnCancelled);
        push(&mut history, "again");

        assert_in_order(&history, &["The ans", "Cancelled", "› again"]);
        assert!(!render(&history).contains("Queued"));
    }

    fn push(history: &mut History, text: &str) {
        history.push_user_message(text.to_owned());
    }

    fn chunk(text: &str) -> AgentEvent {
        AgentEvent::TextChunk(text.to_owned())
    }

    fn sent(message: &str) -> AgentEvent {
        AgentEvent::QueuedMessagesSent(vec![message.to_owned()])
    }

    /// Its message starts with "stream ended".
    fn failed() -> AgentEvent {
        AgentEvent::TurnFailed(ProviderError::StreamClosed)
    }

    fn assert_in_order(history: &History, texts: &[&str]) {
        let screen = render(history);
        let mut rest = screen.as_str();
        for text in texts {
            let Some((_, after)) = rest.split_once(text) else {
                panic!("{text:?} is missing or out of order in {screen:?}");
            };
            rest = after;
        }
    }

    fn render(history: &History) -> String {
        render_to_text(history, 60, 30)
    }
}
