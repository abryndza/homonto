//! What the timeline holds and how it changes. How it looks is up to `TimelineView`.

use std::{future::pending, time::Instant};

use homonto::{
    agent::{AgentEvent, Answer, PermissionRequest},
    tool::ToolResult,
};
use ratatui::{
    buffer::Buffer,
    layout::{Position, Rect},
};

use crate::{
    components::timeline::{
        anchor::Anchor,
        banner::Banner,
        entry::Entry,
        layout::Layout,
        question::Question,
        thinking::Thinking,
        tool_call::ToolCall,
        view::{Drawn, TimelineView},
    },
    kit::{Clock, Handled, Hits},
    terminal::{Input, Scroll},
};

/// How far one turn of the mouse wheel scrolls.
const WHEEL_ROWS: usize = 1;

/// The banner, the conversation, what the model thinks about now, then the messages that wait to
/// join the conversation, then the open question. Built only from the agent loop's events, which
/// say when a message waits and when it joins, and from its permission requests.
#[derive(Default)]
pub(crate) struct Timeline {
    banner: Banner,
    entries: Vec<Entry>,
    /// Set while the app waits for the model.
    thinking: Option<Thinking>,
    queued_messages: Vec<String>,
    question: Option<Question>,
    /// After changing an entry in place, call `layout.forget_from` for it.
    layout: Layout,
    /// `None` keeps the newest row in view.
    anchor: Option<Anchor>,
    /// Where the timeline was last drawn.
    area: Rect,
    hits: Hits<Target>,
}

/// What a click on the timeline can hit.
#[derive(Clone, Copy)]
enum Target {
    Horse,
    Answer(Answer),
}

impl Timeline {
    /// `now` is when the event came.
    pub(crate) fn handle_agent_event(&mut self, event: AgentEvent, now: Instant) {
        match event {
            AgentEvent::UserMessageSent(text) => {
                self.entries.push(Entry::UserMessage(text));
                self.thinking = Some(Thinking::default());
                self.anchor = None;
            }
            AgentEvent::UserMessageQueued(text) => {
                self.queued_messages.push(text);
                self.anchor = None;
            }
            AgentEvent::QueuedMessagesSent => {
                // After a steer, nothing else says that the response was cancelled.
                self.abort_running_tool_calls();
                let messages = self.queued_messages.drain(..);
                self.entries.extend(messages.map(Entry::UserMessage));
                self.thinking = Some(Thinking::default());
            }
            AgentEvent::ReasoningSummaryPartStarted => {
                self.thinking.get_or_insert_default().start_part();
            }
            AgentEvent::ReasoningSummaryChunk(text) => {
                self.thinking.get_or_insert_default().push_chunk(&text);
            }
            AgentEvent::TextChunk(text) => {
                self.thinking = None;
                self.push_text(text);
            }
            AgentEvent::ToolCallStarted {
                call_id,
                description,
            } => {
                self.start_tool_call(call_id, description, now);
            }
            AgentEvent::ToolCallFinished { call_id, result } => {
                self.finish_tool_call(&call_id, result);
            }
            AgentEvent::TurnDone => self.thinking = None,
            AgentEvent::TurnCancelled => {
                self.thinking = None;
                self.abort_running_tool_calls();
                self.entries.push(Entry::Cancelled);
            }
            AgentEvent::TurnFailed(error) => {
                self.thinking = None;
                self.abort_running_tool_calls();
                self.entries.push(Entry::Error(error.to_string()));
            }
            // Nothing to show for it yet.
            AgentEvent::Usage(_) => {}
        }
    }

    /// Also scrolls down to the buttons.
    pub(crate) fn open_question(&mut self, request: PermissionRequest) {
        self.question = Some(Question::new(request));
        self.anchor = None;
    }

    pub(crate) fn has_question(&self) -> bool {
        self.question.is_some()
    }

    /// Finishes when nobody waits for the answer to the open question any more, never without a
    /// question. Dropping the future loses nothing.
    pub(crate) async fn question_abandoned(&mut self) {
        match &mut self.question {
            Some(question) => question.abandoned().await,
            None => pending().await,
        }
    }

    pub(crate) fn close_question(&mut self) {
        self.question = None;
    }

    /// An open question takes every key, so none reaches the chat input while it waits.
    pub(crate) fn key(&mut self, input: &Input, now: Instant) -> Handled {
        let Some(question) = self.question.take() else {
            return Handled::Ignored;
        };
        self.question = question.handle(input, now);
        Handled::Consumed
    }

    fn push_text(&mut self, chunk: String) {
        if let Some(Entry::AssistantMessage(text)) = self.entries.last_mut() {
            text.push_str(&chunk);
            self.layout.forget_from(self.entries.len() - 1);
        } else {
            self.entries.push(Entry::AssistantMessage(chunk));
        }
    }

    fn start_tool_call(&mut self, call_id: String, description: String, now: Instant) {
        self.thinking = None;
        let call = ToolCall::new(call_id, description, now);
        self.entries.push(Entry::ToolCall(call));
    }

    fn finish_tool_call(&mut self, call_id: &str, result: ToolResult) {
        let newest = tool_calls(&mut self.entries).rfind(|(_, call)| call.call_id() == call_id);
        if let Some((index, call)) = newest {
            call.finish(result);
            self.layout.forget_from(index);
        }
        // The results go to the model once every call has finished.
        if !tool_calls(&mut self.entries).any(|(_, call)| call.is_running()) {
            self.thinking = Some(Thinking::default());
        }
    }

    fn abort_running_tool_calls(&mut self) {
        for (index, call) in tool_calls(&mut self.entries) {
            if call.is_running() {
                call.abort();
                self.layout.forget_from(index);
            }
        }
    }

    /// Counts the rows of the entries that changed since the last draw, then draws, and keeps
    /// where the clickable parts landed until the next draw.
    pub(crate) fn draw(&mut self, area: Rect, buf: &mut Buffer, clock: &mut Clock) {
        self.area = area;
        self.layout.measure(&self.entries, area.width);
        if let Some(question) = &mut self.question {
            question.drawn(clock.now());
        }

        let drawn = self.view().draw(area, buf, clock);

        // A taller screen can reach the newest row without any scrolling.
        if drawn.newest_in_view {
            self.anchor = None;
        }
        self.keep_targets(&drawn);
    }

    fn keep_targets(&mut self, drawn: &Drawn) {
        self.hits.clear();
        if let Some(header) = drawn.header
            && let Some(horse) = self.banner.horse_area(self.area.width)
        {
            self.hits.add(header.to_screen(horse), Target::Horse);
        }
        if let Some((question, rows)) = drawn.question {
            let buttons = Question::buttons(rows, self.area.width)
                .into_iter()
                .flatten();
            for (button, answer) in buttons {
                self.hits
                    .add(question.to_screen(button), Target::Answer(answer));
            }
        }
    }

    /// A click on a button of the question answers it, and one on the banner horse plays one of
    /// its animations. It hits what the last draw showed.
    pub(crate) fn click(&mut self, position: Position, now: Instant) {
        match self.hits.target_at(position) {
            Some(Target::Horse) => self.banner.play_random(now),
            Some(Target::Answer(answer)) => self.answer(answer),
            None => {}
        }
    }

    fn answer(&mut self, answer: Answer) {
        if let Some(question) = self.question.take() {
            question.answer(answer);
        }
    }

    /// A page is as high as the timeline was last drawn.
    pub(crate) fn scroll(&mut self, scroll: Scroll) {
        let page = usize::from(self.area.height);
        match scroll {
            Scroll::PageUp => self.scroll_up(page),
            Scroll::PageDown => self.scroll_down(page),
            Scroll::WheelUp => self.scroll_up(WHEEL_ROWS),
            Scroll::WheelDown => self.scroll_down(WHEEL_ROWS),
        }
    }

    fn scroll_up(&mut self, rows: usize) {
        self.scroll_to(|top| top.saturating_sub(rows));
    }

    /// Back at the newest row, the view follows it again.
    fn scroll_down(&mut self, rows: usize) {
        self.scroll_to(|top| top + rows);
    }

    fn scroll_to(&mut self, new_top: impl FnOnce(usize) -> usize) {
        let area = self.area;
        self.layout.measure(&self.entries, area.width);
        let view = self.view();
        self.anchor = view.anchor_at(new_top(view.top(area)), area);
    }

    fn view(&self) -> TimelineView<'_> {
        TimelineView {
            banner: &self.banner,
            entries: &self.entries,
            layout: &self.layout,
            thinking: self.thinking.as_ref(),
            queued_messages: &self.queued_messages,
            question: self.question.as_ref(),
            anchor: self.anchor,
        }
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
    use std::time::Duration;

    use homonto::{
        agent::Answer,
        provider::ProviderError,
        tool::{Preview, ToolError, ToolOutput},
    };
    use ratatui::style::Color;
    use tokio::sync::oneshot::Receiver;

    use ratatui::widgets::Widget;

    use super::*;
    use crate::test_support::{
        buffer_text, draw_to_buffer, permission_request, render_to_buffer, render_to_text, rows,
    };

    /// Draws at the current time, for tests that don't look at animations.
    impl Widget for &mut Timeline {
        fn render(self, area: Rect, buf: &mut Buffer) {
            let now = Instant::now();
            self.draw(area, buf, &mut Clock::new(now, now));
        }
    }

    /// Not at the top left corner, so a click has to count from where the timeline is.
    const AREA: Rect = Rect::new(5, 2, 60, 12);
    const HORSE: Position = Position::new(11, 5);

    #[test]
    fn clicking_the_horse_plays_an_animation_until_it_ends() {
        let mut timeline = Timeline::default();
        let now = Instant::now();
        draw_at(&mut timeline, now, now);

        timeline.click(HORSE, now);

        let (_, next_redraw) = draw_at(&mut timeline, now, now);
        assert!(next_redraw.is_some());
        let (_, next_redraw) = draw_at(&mut timeline, now, now + Duration::from_secs(5));
        assert_eq!(next_redraw, None);
    }

    #[test]
    fn clicking_where_the_horse_was_does_nothing_after_it_scrolled_away() {
        let mut timeline = Timeline::default();
        for event in messages(10) {
            handle(&mut timeline, event);
        }
        let now = Instant::now();
        draw_at(&mut timeline, now, now);

        timeline.click(HORSE, now);

        let (_, next_redraw) = draw_at(&mut timeline, now, now);
        assert_eq!(next_redraw, None);
    }

    #[test]
    fn answer_grows_with_each_chunk() {
        let mut timeline = timeline_after([sent("question"), chunk("The ans"), chunk("wer.")]);

        assert_in_order(&mut timeline, &["› question", "The answer."]);
    }

    #[test]
    fn a_message_after_the_first_frame_shows_below_the_banner() {
        let mut timeline = Timeline::default();
        render(&mut timeline);

        handle(&mut timeline, sent("Hello"));

        assert_in_order(&mut timeline, &["homonto v", "› Hello"]);
    }

    #[test]
    fn a_chunk_after_a_frame_keeps_the_end_of_the_answer_in_view() {
        let mut timeline = timeline_after([sent("question"), chunk("one")]);
        render_to_text(&mut timeline, 10, 3);

        handle(&mut timeline, chunk("\ntwo\nthree\nfour"));

        let screen = render_to_text(&mut timeline, 10, 3);
        assert_eq!(rows(&screen, 10), ["three", "four", ""]);
    }

    #[test]
    fn queued_messages_stay_at_the_bottom_of_a_full_screen() {
        let mut timeline = timeline_after([sent("question"), chunk("one\ntwo\nthree")]);
        handle(&mut timeline, queued("more"));

        let screen = render_to_text(&mut timeline, 10, 4);

        assert_eq!(rows(&screen, 10), ["", "Queued", "› more", ""]);
    }

    #[test]
    fn a_new_width_lays_the_timeline_out_again() {
        let mut timeline = timeline_after([sent("one two three four"), AgentEvent::TurnDone]);
        render_to_text(&mut timeline, 30, 4);

        let screen = render_to_text(&mut timeline, 10, 4);

        assert_eq!(rows(&screen, 10), ["", "› one two", "three four", ""]);
    }

    #[test]
    fn each_message_has_its_own_answer() {
        let mut timeline = timeline_after([
            sent("first question"),
            chunk("First answer."),
            AgentEvent::TurnDone,
            sent("second question"),
            chunk("Second answer."),
        ]);

        assert_in_order(
            &mut timeline,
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
        let mut timeline = timeline_after([
            sent("question"),
            chunk("The ans"),
            queued("one more thing"),
            chunk("wer."),
        ]);

        assert_in_order(
            &mut timeline,
            &["› question", "The answer.", "Queued", "› one more thing"],
        );
    }

    #[test]
    fn queued_messages_join_the_conversation_in_order() {
        let mut timeline = timeline_after([
            sent("question"),
            chunk("The answer."),
            queued("and"),
            queued("then"),
            AgentEvent::QueuedMessagesSent,
            chunk("Sure."),
        ]);

        assert_in_order(&mut timeline, &["The answer.", "› and", "› then", "Sure."]);
        assert!(!render(&mut timeline).contains("Queued"));
    }

    #[test]
    fn messages_with_the_same_text_are_separate() {
        let mut timeline = timeline_after([
            sent("go on"),
            queued("go on"),
            AgentEvent::QueuedMessagesSent,
            queued("go on"),
        ]);

        assert_in_order(&mut timeline, &["› go on", "› go on", "Queued", "› go on"]);
    }

    #[test]
    fn failed_turn_shows_the_error() {
        let failed = AgentEvent::TurnFailed(ProviderError::StreamClosed);

        let mut timeline = timeline_after([sent("question"), failed]);

        assert_in_order(&mut timeline, &["› question", "stream ended"]);
    }

    #[test]
    fn cancelled_turn_keeps_the_answer_so_far() {
        let mut timeline = timeline_after([
            sent("question"),
            chunk("The ans"),
            AgentEvent::TurnCancelled,
        ]);

        assert_in_order(&mut timeline, &["The ans", "Cancelled"]);
    }

    #[test]
    fn a_tool_call_shows_between_the_texts_around_it() {
        let mut timeline = timeline_after([
            chunk("Let me check."),
            started("a", "read Cargo.toml"),
            finished("a"),
            chunk("It is homonto."),
        ]);

        assert_eq!(
            small_screen(&mut timeline),
            ["● read Cargo.toml", "", "It is homonto.", ""]
        );
        assert_in_order(
            &mut timeline,
            &["Let me check.", "● read", "It is homonto."],
        );
    }

    #[test]
    fn a_finished_tool_call_shows_a_green_dot_instead_of_the_spinner() {
        let mut timeline = timeline_after([started("a", "read a"), started("b", "read b")]);
        assert_in_order(&mut timeline, &["⠋ read a", "⠋ read b"]);

        handle(&mut timeline, finished("b"));

        assert_in_order(&mut timeline, &["⠋ read a", "● read b"]);
        assert_eq!(dots(&mut timeline), [Color::Green]);
    }

    #[test]
    fn a_failed_tool_call_shows_its_error() {
        let mut timeline = timeline_after([started("a", "fly {}")]);
        render(&mut timeline);

        handle(
            &mut timeline,
            AgentEvent::ToolCallFinished {
                call_id: "a".to_owned(),
                result: Err(ToolError::UnknownTool("fly".to_owned())),
            },
        );
        handle(&mut timeline, AgentEvent::TurnDone);

        assert_eq!(
            small_screen(&mut timeline),
            ["", "● fly {}", "  unknown tool: fly", ""]
        );
        assert_eq!(dots(&mut timeline), [Color::Red]);
    }

    #[test]
    fn a_tool_call_that_ran_out_of_time_shows_only_that() {
        let mut timeline = timeline_after([started("a", "bash sleep 100")]);
        render(&mut timeline);
        let output = ToolOutput("some\nlines\n[timed out after 60 s]".to_owned());

        handle(
            &mut timeline,
            AgentEvent::ToolCallFinished {
                call_id: "a".to_owned(),
                result: Err(ToolError::TimedOut {
                    limit: Duration::from_secs(60),
                    output,
                }),
            },
        );
        handle(&mut timeline, AgentEvent::TurnDone);

        assert_eq!(
            small_screen(&mut timeline),
            ["", "● bash sleep 100", "  timed out after 60 s", ""]
        );
        assert_eq!(dots(&mut timeline), [Color::Red]);
    }

    #[test]
    fn a_tool_call_that_still_runs_is_aborted_when_its_response_ends_early() {
        let ends = [
            AgentEvent::TurnCancelled,
            AgentEvent::TurnFailed(ProviderError::StreamClosed),
            // After a steer the turn goes on, so this is the only event.
            AgentEvent::QueuedMessagesSent,
        ];
        for end in ends {
            let mut timeline = timeline_after([
                started("a", "read a"),
                started("b", "read b"),
                finished("a"),
                end,
            ]);

            assert_in_order(&mut timeline, &["● read a", "● read b aborted"]);
            assert!(!render(&mut timeline).contains("read a aborted"));
        }
    }

    #[test]
    fn a_call_id_used_again_belongs_to_the_newest_call() {
        let mut timeline = timeline_after([
            started("a", "read one"),
            AgentEvent::TurnCancelled,
            started("a", "read two"),
            finished("a"),
        ]);

        assert_eq!(dots(&mut timeline), [Color::DarkGray, Color::Green]);
    }

    #[test]
    fn a_long_tool_call_is_cut_to_one_row() {
        let mut timeline = timeline_after([
            chunk("Let me check."),
            started("a", "read a/very/long/path/to/some/file.rs"),
        ]);

        assert_eq!(
            without_spinner(small_screen(&mut timeline)),
            ["Let me check.", "", " read a/very/long/path/to/so…", ""]
        );
    }

    #[test]
    fn an_aborted_tool_call_keeps_one_row_with_its_mark() {
        let mut timeline = timeline_after([
            chunk("Let me check."),
            started("a", "read a/very/long/path/to/some/file.rs"),
            AgentEvent::QueuedMessagesSent,
            AgentEvent::TurnDone,
        ]);

        assert_eq!(
            small_screen(&mut timeline),
            ["Let me check.", "", "● read a/very/long/pa… aborted", ""]
        );
    }

    #[test]
    fn a_tool_call_of_many_lines_shows_only_the_first() {
        let mut timeline = timeline_after([started("a", "bash\ncargo test")]);

        assert_in_order(&mut timeline, &["bash…"]);
        assert!(!render(&mut timeline).contains("cargo test"));
    }

    #[test]
    fn control_characters_of_a_tool_call_do_not_reach_the_screen() {
        let mut timeline = timeline_after([started("a", "read \u{1b}[2Jfile\u{7}")]);

        let screen = render(&mut timeline);

        assert!(screen.contains(" read [2Jfile"));
        assert!(!screen.contains(char::is_control), "{screen:?}");
    }

    #[test]
    fn a_running_tool_call_shows_a_spinner_that_turns() {
        let start = Instant::now();
        let mut timeline = Timeline::default();
        timeline.handle_agent_event(started("a", "read a"), start);

        let (screen, next_redraw) = draw_at(&mut timeline, start, start + ms(100));

        assert!(screen.contains("⠙ read a"), "{screen:?}");
        assert_eq!(next_redraw, Some(start + ms(160)));
    }

    #[test]
    fn a_running_tool_call_shows_how_long_it_has_run_after_a_second() {
        let start = Instant::now();
        let mut timeline = Timeline::default();
        timeline.handle_agent_event(started("a", "bash cargo test"), start);

        let row_at = |timeline: &mut Timeline, millis| {
            row_with(timeline, "cargo test", start, start + ms(millis))
        };

        assert!(row_at(&mut timeline, 999).ends_with("bash cargo test"));
        assert!(row_at(&mut timeline, 42_500).ends_with("bash cargo test  42s"));
    }

    #[test]
    fn a_long_running_tool_call_is_cut_to_keep_its_time_in_the_row() {
        let start = Instant::now();
        let mut timeline = Timeline::default();
        let description = format!("bash cargo test {}", "--some-flag ".repeat(10));
        timeline.handle_agent_event(started("a", &description), start);

        let row = row_with(&mut timeline, "cargo test", start, start + ms(42_000));

        assert!(row.ends_with("…  42s"), "{row:?}");
    }

    #[test]
    fn a_running_tool_call_in_a_narrow_screen_drops_its_time_and_keeps_one_row() {
        let start = Instant::now();
        let mut timeline = Timeline::default();
        timeline.handle_agent_event(started("a", "bash cargo test"), start);
        let narrow = Rect::new(0, 0, 6, 30);
        let mut clock = Clock::new(start, start + ms(42_000));

        let buffer = draw_to_buffer(narrow, |area, buf| timeline.draw(area, buf, &mut clock));

        let rows = rows(&buffer_text(&buffer), usize::from(narrow.width));
        let call = rows.iter().position(|row| row.contains('…'));
        let below = rows.get(call.expect("the call is not on screen") + 1);
        assert_eq!(below.map(String::as_str), Some(""), "{rows:?}");
    }

    #[test]
    fn a_running_tool_call_keeps_its_time_when_one_column_of_the_description_fits_next_to_it() {
        let rows = running_call_rows_at_width(8);

        assert!(rows.contains(&"⠋ …  42s".to_owned()), "{rows:?}");
    }

    #[test]
    fn a_running_tool_call_drops_its_time_when_no_column_of_the_description_fits_next_to_it() {
        let rows = running_call_rows_at_width(7);

        assert!(
            rows.contains(&"⠋ bash c".to_owned()) || rows.contains(&"⠋ bash …".to_owned()),
            "{rows:?}"
        );
    }

    #[test]
    fn a_finished_tool_call_does_not_show_its_time() {
        let start = Instant::now();
        let mut timeline = Timeline::default();
        timeline.handle_agent_event(started("a", "bash cargo test"), start);
        timeline.handle_agent_event(finished("a"), start + ms(5_000));

        let row = row_with(&mut timeline, "cargo test", start, start + ms(5_000));

        assert_eq!(row, "● bash cargo test");
    }

    #[test]
    fn the_model_thinks_below_the_message_until_something_comes() {
        let ends = [
            chunk("The answer."),
            AgentEvent::TurnDone,
            AgentEvent::TurnCancelled,
            AgentEvent::TurnFailed(ProviderError::StreamClosed),
        ];
        for end in ends {
            let mut timeline = timeline_after([sent("question")]);
            assert_in_order(&mut timeline, &["› question", "Thinking…"]);

            handle(&mut timeline, end);

            assert!(!render(&mut timeline).contains("Thinking…"));
            let now = Instant::now();
            assert_eq!(draw_at(&mut timeline, now, now).1, None);
        }
    }

    #[test]
    fn the_model_stops_thinking_when_a_tool_call_starts() {
        let mut timeline = timeline_after([sent("question")]);

        handle(&mut timeline, started("a", "read a"));

        assert!(!render(&mut timeline).contains("Thinking…"));
    }

    #[test]
    fn the_title_of_the_reasoning_shows_below_the_newest_entry() {
        let mut timeline = timeline_after([
            sent("question"),
            chunk("Let me think."),
            AgentEvent::ReasoningSummaryPartStarted,
            reasoning("**Reading**\n\nFirst."),
            AgentEvent::ReasoningSummaryPartStarted,
            reasoning("**Answering**\n\nThen."),
        ]);

        assert_in_order(&mut timeline, &["Let me think.", "Answering"]);
        assert!(!render(&mut timeline).contains("Reading"));
    }

    #[test]
    fn the_model_thinks_again_once_every_tool_call_has_finished() {
        let mut timeline = timeline_after([
            started("a", "read a"),
            started("b", "read b"),
            finished("a"),
        ]);
        assert!(!render(&mut timeline).contains("Thinking…"));

        handle(&mut timeline, finished("b"));

        assert_in_order(&mut timeline, &["● read b", "Thinking…"]);
    }

    #[test]
    fn the_model_thinks_again_after_the_queued_messages_join() {
        let mut timeline = timeline_after([
            sent("question"),
            chunk("The ans"),
            queued("more"),
            AgentEvent::QueuedMessagesSent,
        ]);

        assert_in_order(&mut timeline, &["The ans", "› more", "Thinking…"]);
    }

    #[test]
    fn queued_messages_stay_below_the_thinking() {
        let mut timeline = timeline_after([sent("question"), queued("more")]);

        assert_eq!(small_screen(&mut timeline), ["", "Queued", "› more", ""]);
        assert_in_order(
            &mut timeline,
            &["› question", "Thinking…", "Queued", "› more"],
        );
    }

    #[test]
    fn the_spinner_turns_while_the_model_thinks() {
        let mut timeline = timeline_after([sent("question")]);
        let epoch = Instant::now();
        let (screen, _) = draw_at(&mut timeline, epoch, epoch);
        assert!(screen.contains("⠋ Thinking…"));

        let (screen, next_redraw) =
            draw_at(&mut timeline, epoch, epoch + Duration::from_millis(100));

        assert!(screen.contains("⠙ Thinking…"));
        assert_eq!(next_redraw, Some(epoch + Duration::from_millis(160)));
    }

    #[test]
    fn scrolling_up_shows_the_rows_above() {
        let mut timeline = timeline_after(messages(10));

        small_screen(&mut timeline);

        timeline.scroll_up(3);

        assert_eq!(
            small_screen(&mut timeline),
            ["", "› message 7", "", "› message 8"]
        );
    }

    #[test]
    fn scrolling_up_stops_at_the_top_of_the_timeline() {
        let mut timeline = timeline_after(messages(10));
        let now = Instant::now();
        draw_at(&mut timeline, now, now);

        timeline.scroll_up(1000);

        draw_at(&mut timeline, now, now);
        timeline.click(HORSE, now);
        assert!(draw_at(&mut timeline, now, now).1.is_some());
    }

    #[test]
    fn the_first_message_can_be_right_at_the_top_of_the_screen() {
        let mut timeline = timeline_after(messages(10));

        // Ten messages take 20 rows, and the last 4 of them are on screen.
        small_screen(&mut timeline);
        timeline.scroll_up(16);

        assert_eq!(
            small_screen(&mut timeline),
            ["› message 0", "", "› message 1", ""]
        );
    }

    #[test]
    fn scrolling_down_shows_the_rows_below() {
        let mut timeline = timeline_after(messages(10));
        small_screen(&mut timeline);
        timeline.scroll_up(6);

        timeline.scroll_down(2);

        assert_eq!(
            small_screen(&mut timeline),
            ["› message 6", "", "› message 7", ""]
        );
    }

    #[test]
    fn scrolling_down_stops_at_the_newest_row() {
        let mut timeline = timeline_after(messages(10));
        small_screen(&mut timeline);
        timeline.scroll_up(3);

        timeline.scroll_down(1000);

        assert_eq!(
            small_screen(&mut timeline),
            ["› message 8", "", "› message 9", ""]
        );
    }

    #[test]
    fn a_growing_answer_does_not_move_a_view_scrolled_up() {
        let mut timeline = timeline_after(messages(10));
        handle(&mut timeline, chunk("one"));
        small_screen(&mut timeline);
        timeline.scroll_up(3);
        let before = small_screen(&mut timeline);

        handle(&mut timeline, chunk("\ntwo\nthree"));

        assert_eq!(small_screen(&mut timeline), before);
    }

    #[test]
    fn a_view_scrolled_back_down_follows_the_growing_answer() {
        let mut timeline = timeline_after(messages(10));
        handle(&mut timeline, chunk("one"));
        small_screen(&mut timeline);
        timeline.scroll_up(3);

        timeline.scroll_down(3);
        handle(&mut timeline, chunk("\ntwo\nthree\nfour"));

        assert_eq!(small_screen(&mut timeline), ["two", "three", "four", ""]);
    }

    #[test]
    fn a_timeline_shorter_than_the_screen_follows_the_answer_after_scrolling_up() {
        let mut timeline = timeline_after([chunk("one")]);
        render_to_buffer(&mut timeline, AREA);
        timeline.scroll_up(3);

        handle(&mut timeline, chunk(&"\nmore".repeat(20)));
        handle(&mut timeline, chunk("\nlast"));

        let screen = render_to_text(&mut timeline, AREA.width, AREA.height);
        assert!(screen.contains("last"));
    }

    #[test]
    fn a_message_the_user_sends_brings_the_newest_row_back() {
        let mut timeline = timeline_after(messages(10));
        small_screen(&mut timeline);
        timeline.scroll_up(6);

        handle(&mut timeline, sent("new"));
        handle(&mut timeline, AgentEvent::TurnDone);

        assert_eq!(
            small_screen(&mut timeline),
            ["› message 9", "", "› new", ""]
        );
    }

    #[test]
    fn a_message_the_user_queues_brings_the_newest_row_back() {
        let mut timeline = timeline_after(messages(10));
        small_screen(&mut timeline);
        timeline.scroll_up(6);

        handle(&mut timeline, queued("new"));

        assert_eq!(small_screen(&mut timeline), ["", "Queued", "› new", ""]);
    }

    #[test]
    fn queued_messages_joining_the_conversation_do_not_move_a_view_scrolled_up() {
        let mut timeline = timeline_after(messages(10));
        handle(&mut timeline, queued("new"));
        small_screen(&mut timeline);
        timeline.scroll_up(6);
        let before = small_screen(&mut timeline);

        handle(&mut timeline, AgentEvent::QueuedMessagesSent);

        assert_eq!(small_screen(&mut timeline), before);
    }

    #[test]
    fn a_new_width_keeps_the_entry_at_the_top_of_the_screen() {
        let mut timeline = timeline_after([
            sent("one two three four"),
            sent("five six seven eight"),
            sent("nine ten eleven twelve"),
            AgentEvent::TurnDone,
        ]);
        let wide = Rect::new(0, 0, 30, 2);
        render_to_buffer(&mut timeline, wide);
        timeline.scroll_up(2);

        let screen = render_to_text(&mut timeline, 12, 2);

        assert_eq!(rows(&screen, 12), ["› five six", "seven eight"]);
    }

    #[test]
    fn a_wider_screen_keeps_an_entry_that_got_shorter_at_the_top() {
        let mut timeline = timeline_after([
            sent("one two three four five six"),
            sent("seven"),
            sent("eight"),
            AgentEvent::TurnDone,
        ]);
        let narrow = Rect::new(0, 0, 8, 2);
        render_to_buffer(&mut timeline, narrow);
        timeline.scroll_up(4);
        assert_eq!(
            rows(&render_to_text(&mut timeline, 8, 2), 8),
            ["five six", ""]
        );

        let screen = render_to_text(&mut timeline, 30, 3);

        assert_eq!(rows(&screen, 30), ["", "› seven", ""]);
    }

    #[test]
    fn a_screen_tall_enough_for_the_newest_row_follows_the_answer_again() {
        let mut timeline = timeline_after(messages(10));
        handle(&mut timeline, chunk("one"));
        small_screen(&mut timeline);
        timeline.scroll_up(2);
        render_to_text(&mut timeline, 30, 8);

        handle(&mut timeline, chunk("\ntwo\nthree\nfour"));

        assert_eq!(small_screen(&mut timeline), ["two", "three", "four", ""]);
    }

    #[test]
    fn a_queue_taller_than_the_screen_scrolls_too() {
        let mut timeline = timeline_after(messages(1));
        for number in 0..5 {
            handle(&mut timeline, queued(&format!("queued {number}")));
        }

        small_screen(&mut timeline);

        timeline.scroll_up(2);

        assert_eq!(
            small_screen(&mut timeline),
            ["› queued 2", "", "› queued 3", ""]
        );
    }

    #[test]
    fn a_question_shows_below_the_queued_messages() {
        let mut timeline = timeline_after([started("a", "edit README.md"), queued("more")]);

        let _answer = ask(&mut timeline, "allow changing the readme", Preview::None);

        assert_in_order(
            &mut timeline,
            &[
                "edit README.md",
                "› more",
                "Allow changing the readme?",
                "Yes (Enter)",
            ],
        );
    }

    #[test]
    fn a_new_question_scrolls_to_its_buttons() {
        let mut timeline = timeline_after(messages(10));
        small_screen(&mut timeline);
        timeline.scroll_up(6);

        let _answer = ask(&mut timeline, "edit README.md", long_preview());

        assert_eq!(
            small_screen(&mut timeline),
            ["▌ line 9", "▌", "▌  Yes (Enter)    No (Esc)", "▌"]
        );
    }

    #[test]
    fn scrolling_up_shows_the_start_of_the_question() {
        let mut timeline = timeline_after(messages(10));
        let _answer = ask(&mut timeline, "edit README.md", long_preview());

        // Two blank lines around the description, ten lines, and two around the buttons.
        small_screen(&mut timeline);
        timeline.scroll_up(16 - 4);

        assert_eq!(
            small_screen(&mut timeline),
            ["▌", "▌ Edit README.md?", "▌", "▌ line 0"]
        );
    }

    #[test]
    fn only_the_question_has_a_background() {
        let mut timeline = timeline_after([started("a", "read a")]);
        let _answer = ask(&mut timeline, "edit README.md", Preview::None);
        let wide = Rect::new(0, 0, 30, 7);

        let buffer = render_to_buffer(&mut timeline, wide);

        // The tool call and its blank line, then the five rows of the question.
        let has_background = wide
            .rows()
            .map(|row| row.positions().all(|cell| buffer[cell].bg != Color::Reset));
        assert_eq!(
            has_background.collect::<Vec<_>>(),
            [false, false, true, true, true, true, true]
        );
    }

    #[test]
    fn clicking_a_button_answers() {
        for (button, expected) in [("Yes", Answer::Approved), ("No", Answer::Refused)] {
            let mut timeline = Timeline::default();
            let mut answer = ask(&mut timeline, "edit README.md", long_preview());
            let position = position_of(button, &mut timeline);

            timeline.click(position, Instant::now());

            assert_eq!(answer.try_recv(), Ok(expected));
            assert!(!timeline.has_question());
        }
    }

    #[test]
    fn a_click_after_scrolling_hits_what_is_on_screen() {
        let mut timeline = Timeline::default();
        let mut answer = ask(&mut timeline, "edit README.md", long_preview());
        let old_position = position_of("Yes", &mut timeline);

        render_to_buffer(&mut timeline, AREA);

        timeline.scroll_up(1);
        render_to_buffer(&mut timeline, AREA);
        timeline.click(old_position, Instant::now());

        assert!(answer.try_recv().is_err());
        assert!(timeline.has_question());
    }

    #[test]
    fn a_click_beside_a_button_answers_nothing() {
        let mut timeline = Timeline::default();
        let mut answer = ask(&mut timeline, "edit README.md", long_preview());
        // "Yes" starts one column into its button, which starts after a margin of two.
        let yes = position_of("Yes", &mut timeline);

        timeline.click(Position::new(yes.x - 2, yes.y), Instant::now());

        assert!(answer.try_recv().is_err());
        assert!(timeline.has_question());
    }

    fn ask(timeline: &mut Timeline, description: &str, preview: Preview) -> Receiver<Answer> {
        let (request, answer) = permission_request(description, preview);
        timeline.open_question(request);
        answer
    }

    /// "line 0", "line 1"… Longer than `SMALL`, and than `AREA` together with the banner.
    fn long_preview() -> Preview {
        let lines: Vec<String> = (0..10).map(|number| format!("line {number}")).collect();
        Preview::Plain(lines.join("\n"))
    }

    /// Where `text` starts when the timeline is drawn in `AREA`.
    fn position_of(text: &str, timeline: &mut Timeline) -> Position {
        let buffer = render_to_buffer(timeline, AREA);
        AREA.positions()
            .find(|&Position { x, y }| {
                let cells = (x..AREA.right()).map(|column| buffer[(column, y)].symbol());
                cells.collect::<String>().starts_with(text)
            })
            .expect("the text is not on screen")
    }

    /// Shows the last two messages of `messages`, each with the blank line after it.
    const SMALL: Rect = Rect::new(0, 0, 30, 4);

    /// The rows with the spinner of a running tool call cut off, so a test that is not about the
    /// spinner doesn't depend on its frame.
    fn without_spinner(rows: Vec<String>) -> Vec<String> {
        let is_frame = |c: char| ('\u{2800}'..='\u{28ff}').contains(&c);
        rows.iter()
            .map(|row| row.trim_start_matches(is_frame).to_owned())
            .collect()
    }

    fn small_screen(timeline: &mut Timeline) -> Vec<String> {
        rows(
            &render_to_text(timeline, SMALL.width, SMALL.height),
            usize::from(SMALL.width),
        )
    }

    /// "message 0", "message 1"…
    /// Messages the model has already dealt with.
    fn messages(count: usize) -> impl Iterator<Item = AgentEvent> {
        let messages = (0..count).map(|number| sent(&format!("message {number}")));
        messages.chain([AgentEvent::TurnDone])
    }

    fn timeline_after(events: impl IntoIterator<Item = AgentEvent>) -> Timeline {
        let mut timeline = Timeline::default();
        for event in events {
            handle(&mut timeline, event);
        }
        timeline
    }

    fn handle(timeline: &mut Timeline, event: AgentEvent) {
        timeline.handle_agent_event(event, Instant::now());
    }

    fn sent(message: &str) -> AgentEvent {
        AgentEvent::UserMessageSent(message.to_owned())
    }

    fn queued(message: &str) -> AgentEvent {
        AgentEvent::UserMessageQueued(message.to_owned())
    }

    fn reasoning(text: &str) -> AgentEvent {
        AgentEvent::ReasoningSummaryChunk(text.to_owned())
    }

    fn chunk(text: &str) -> AgentEvent {
        AgentEvent::TextChunk(text.to_owned())
    }

    fn started(call_id: &str, description: &str) -> AgentEvent {
        AgentEvent::ToolCallStarted {
            call_id: call_id.to_owned(),
            description: description.to_owned(),
        }
    }

    fn finished(call_id: &str) -> AgentEvent {
        AgentEvent::ToolCallFinished {
            call_id: call_id.to_owned(),
            result: Ok(ToolOutput("the output".to_owned())),
        }
    }

    /// The colors of the dots before the tool calls, from the top.
    fn dots(timeline: &mut Timeline) -> Vec<Color> {
        let buffer = render_to_buffer(timeline, Rect::new(0, 0, 60, 30));
        let dots = buffer.content.iter().filter(|cell| cell.symbol() == "●");
        dots.map(|cell| cell.fg).collect()
    }

    fn assert_in_order(timeline: &mut Timeline, texts: &[&str]) {
        let screen = render(timeline);
        let mut rest = screen.as_str();
        for text in texts {
            let Some((_, after)) = rest.split_once(text) else {
                panic!("{text:?} is missing or out of order in {screen:?}");
            };
            rest = after;
        }
    }

    fn render(timeline: &mut Timeline) -> String {
        render_to_text(timeline, 60, 30)
    }

    /// The first row with `text`, drawn like `draw_at` does. Empty when there is none.
    fn row_with(timeline: &mut Timeline, text: &str, epoch: Instant, now: Instant) -> String {
        let (screen, _) = draw_at(timeline, epoch, now);
        let rows = rows(&screen, usize::from(AREA.width));
        let row = rows.into_iter().find(|row| row.contains(text));
        row.unwrap_or_default()
    }

    /// The rows of a screen `width` columns wide with a tool call that has run for 42 s.
    fn running_call_rows_at_width(width: u16) -> Vec<String> {
        let start = Instant::now();
        let mut timeline = Timeline::default();
        timeline.handle_agent_event(started("a", "bash cargo test"), start);
        let area = Rect::new(0, 0, width, 30);
        let mut clock = Clock::new(start, start + ms(42_000));

        let buffer = draw_to_buffer(area, |area, buf| timeline.draw(area, buf, &mut clock));

        rows(&buffer_text(&buffer), usize::from(width))
    }

    fn ms(millis: u64) -> Duration {
        Duration::from_millis(millis)
    }

    /// Draws in `AREA` at `now`, with looping animations counted from `epoch`. Returns the screen
    /// and when the timeline asks to be drawn again.
    fn draw_at(timeline: &mut Timeline, epoch: Instant, now: Instant) -> (String, Option<Instant>) {
        let mut clock = Clock::new(epoch, now);
        let buffer = draw_to_buffer(AREA, |area, buf| timeline.draw(area, buf, &mut clock));
        (buffer_text(&buffer), clock.next_redraw())
    }
}
