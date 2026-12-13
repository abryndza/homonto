//! What the history holds and how it changes. How it looks is up to `HistoryView`.

use std::time::Instant;

use homonto::agent::AgentEvent;
use ratatui::{
    buffer::Buffer,
    layout::{Position, Rect},
    widgets::Widget,
};

use crate::components::history::{banner::Banner, entry::Entry, view::HistoryView};

/// The banner, the conversation, then the messages that wait to join it. Built only from the
/// agent loop's events, which say when a message waits and when it joins.
#[derive(Default)]
pub(crate) struct History {
    banner: Banner,
    entries: Vec<Entry>,
    queued_messages: Vec<String>,
}

impl History {
    pub(crate) fn handle_agent_event(&mut self, event: AgentEvent) {
        match event {
            AgentEvent::UserMessageSent(text) => self.entries.push(Entry::UserMessage(text)),
            AgentEvent::UserMessageQueued(text) => self.queued_messages.push(text),
            AgentEvent::QueuedMessagesSent => {
                let messages = self.queued_messages.drain(..);
                self.entries.extend(messages.map(Entry::UserMessage));
            }
            AgentEvent::TextChunk(text) => self.push_text(text),
            AgentEvent::TurnCancelled => self.entries.push(Entry::Cancelled),
            AgentEvent::TurnFailed(error) => self.entries.push(Entry::Error(error.to_string())),
            // Nothing to show for these yet.
            AgentEvent::ReasoningSummaryChunk(_) | AgentEvent::Usage(_) | AgentEvent::TurnDone => {}
        }
    }

    fn push_text(&mut self, chunk: String) {
        if let Some(Entry::AssistantMessage(text)) = self.entries.last_mut() {
            text.push_str(&chunk);
        } else {
            self.entries.push(Entry::AssistantMessage(chunk));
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

    use homonto::provider::ProviderError;

    use super::*;
    use crate::test_support::{render_to_text, rows};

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
            history.handle_agent_event(sent(&format!("message {number}")));
        }

        history.click(HORSE, AREA, Instant::now());

        assert!(!history.is_animating());
    }

    #[test]
    fn answer_grows_with_each_chunk() {
        let history = history_after([sent("question"), chunk("The ans"), chunk("wer.")]);

        assert_in_order(&history, &["› question", "The answer."]);
    }

    #[test]
    fn a_message_after_the_first_frame_shows_below_the_banner() {
        let mut history = History::default();
        render(&history);

        history.handle_agent_event(sent("Hello"));

        assert_in_order(&history, &["homonto v", "› Hello"]);
    }

    #[test]
    fn a_new_width_lays_the_history_out_again() {
        let history = history_after([sent("one two three four")]);
        render_to_text(&history, 30, 4);

        let screen = render_to_text(&history, 10, 4);

        assert_eq!(rows(&screen, 10), ["", "› one two", "three four", ""]);
    }

    #[test]
    fn each_message_has_its_own_answer() {
        let history = history_after([
            sent("first question"),
            chunk("First answer."),
            AgentEvent::TurnDone,
            sent("second question"),
            chunk("Second answer."),
        ]);

        assert_in_order(
            &history,
            &[
                "› first question",
                "First answer.",
                "› second question",
                "Second answer.",
            ],
        );
    }

    #[test]
    fn queued_message_waits_below_the_growing_answer() {
        let history = history_after([
            sent("question"),
            chunk("The ans"),
            queued("one more thing"),
            chunk("wer."),
        ]);

        assert_in_order(
            &history,
            &["› question", "The answer.", "Queued", "› one more thing"],
        );
    }

    #[test]
    fn queued_messages_join_the_conversation_in_order() {
        let history = history_after([
            sent("question"),
            chunk("The answer."),
            queued("and"),
            queued("then"),
            AgentEvent::QueuedMessagesSent,
            chunk("Sure."),
        ]);

        assert_in_order(&history, &["The answer.", "› and", "› then", "Sure."]);
        assert!(!render(&history).contains("Queued"));
    }

    #[test]
    fn messages_with_the_same_text_are_separate() {
        let history = history_after([
            sent("go on"),
            queued("go on"),
            AgentEvent::QueuedMessagesSent,
            queued("go on"),
        ]);

        assert_in_order(&history, &["› go on", "› go on", "Queued", "› go on"]);
    }

    #[test]
    fn failed_turn_shows_the_error() {
        let failed = AgentEvent::TurnFailed(ProviderError::StreamClosed);

        let history = history_after([sent("question"), failed]);

        assert_in_order(&history, &["› question", "stream ended"]);
    }

    #[test]
    fn cancelled_turn_keeps_the_answer_so_far() {
        let history = history_after([
            sent("question"),
            chunk("The ans"),
            AgentEvent::TurnCancelled,
        ]);

        assert_in_order(&history, &["The ans", "Cancelled"]);
    }

    fn history_after(events: impl IntoIterator<Item = AgentEvent>) -> History {
        let mut history = History::default();
        for event in events {
            history.handle_agent_event(event);
        }
        history
    }

    fn sent(message: &str) -> AgentEvent {
        AgentEvent::UserMessageSent(message.to_owned())
    }

    fn queued(message: &str) -> AgentEvent {
        AgentEvent::UserMessageQueued(message.to_owned())
    }

    fn chunk(text: &str) -> AgentEvent {
        AgentEvent::TextChunk(text.to_owned())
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
