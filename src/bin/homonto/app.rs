use std::time::Instant;

use crossterm::event::{Event, KeyEvent, KeyEventKind, MouseEvent};
use homonto::{
    agent::{self, AgentEvent},
    provider::ProviderError,
};
use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Layout, Rect},
    widgets::Widget,
};

use crate::{
    chat_input::ChatInput,
    history::History,
    keymap::{self, Shortcut, Wheel},
    reasoning_status::ReasoningStatus,
};

/// How far one turn of the mouse wheel scrolls the history.
const WHEEL_ROWS: usize = 3;

/// What the event loop has to do after the app handled an event.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Effect {
    Quit,
    CopyToClipboard(String),
    Send(agent::Command),
}

#[derive(Default)]
pub(crate) struct App {
    history: History,
    reasoning_status: ReasoningStatus,
    chat_input: ChatInput,
}

impl App {
    /// `area` is the whole screen, as the app was last drawn in it.
    ///
    /// A resize needs no more than the redraw that follows every event. A key release is
    /// ignored, so a key does not act twice on terminals that report releases.
    #[expect(
        clippy::wildcard_enum_match_arm,
        reason = "the other terminal events need nothing from the app"
    )]
    pub(crate) fn handle_terminal_event(
        &mut self,
        event: &Event,
        area: Rect,
        now: Instant,
    ) -> Option<Effect> {
        match event {
            Event::Key(key) if key.kind == KeyEventKind::Press => self.handle_key(*key),
            Event::Paste(text) => {
                self.handle_paste(text);
                None
            }
            Event::Mouse(mouse) => {
                self.handle_mouse(*mouse, area, now);
                None
            }
            _ => None,
        }
    }

    fn handle_key(&mut self, key: KeyEvent) -> Option<Effect> {
        match keymap::shortcut(key) {
            Some(Shortcut::Interrupt) => Some(self.interrupt()),
            // Only the agent loop knows whether a turn runs; between turns it ignores this.
            Some(Shortcut::Cancel) => Some(Effect::Send(agent::Command::Cancel)),
            Some(Shortcut::Submit) => self.submit(),
            Some(Shortcut::InsertNewline) => {
                self.chat_input.insert_newline();
                None
            }
            Some(Shortcut::ScrollPageUp) => {
                self.history.scroll_page_up();
                None
            }
            Some(Shortcut::ScrollPageDown) => {
                self.history.scroll_page_down();
                None
            }
            None => {
                self.chat_input.handle_key(key);
                None
            }
        }
    }

    pub(crate) fn handle_agent_event(&mut self, event: AgentEvent) {
        if ends_reasoning(&event) {
            self.reasoning_status.hide();
        }

        match event {
            AgentEvent::TextChunk(text) => self.history.push_answer_chunk(text),
            AgentEvent::MessagesSent(messages) => self.send_messages(messages),
            AgentEvent::TurnDone => self.history.end_answer(),
            AgentEvent::TurnCancelled => self.cancel_turn(),
            AgentEvent::TurnFailed(error) => self.fail_turn(&error),
            AgentEvent::ReasoningSummaryPartStarted => self.reasoning_status.start_part(),
            AgentEvent::ReasoningSummaryChunk(text) => self.reasoning_status.push_chunk(&text),
            AgentEvent::Usage(_) => {}
        }
    }

    /// The messages go out with a new request, so its answer is a new one, and the model
    /// thinks again.
    fn send_messages(&mut self, messages: Vec<String>) {
        self.history.end_answer();
        self.history.push_sent_messages(messages);
        self.reasoning_status.start();
    }

    fn cancel_turn(&mut self) {
        self.history.drop_answer();
        self.history.push_cancelled();
    }

    fn fail_turn(&mut self, error: &ProviderError) {
        self.history.drop_answer();
        self.history.push_error(error.to_string());
    }

    fn handle_paste(&mut self, text: &str) {
        self.chat_input.insert_text(text);
    }

    /// A click on the banner horse plays one of its animations; the wheel scrolls the
    /// history.
    fn handle_mouse(&mut self, mouse: MouseEvent, area: Rect, now: Instant) {
        match keymap::wheel(mouse) {
            Some(Wheel::Up) => self.history.scroll_up(WHEEL_ROWS),
            Some(Wheel::Down) => self.history.scroll_down(WHEEL_ROWS),
            None => self.click(mouse, area, now),
        }
    }

    fn click(&mut self, mouse: MouseEvent, area: Rect, now: Instant) {
        let Some(position) = keymap::click(mouse) else {
            return;
        };

        let [history, _, _] = self.layout(area);
        let on_horse = self
            .history
            .horse_area(history)
            .is_some_and(|horse| horse.contains(position));

        if on_horse {
            self.history.play_banner(now);
        }
    }

    pub(crate) fn advance_animations(&mut self, now: Instant) {
        self.history.advance_banner(now);
    }

    pub(crate) fn is_animating(&self) -> bool {
        self.history.is_banner_playing()
    }

    fn layout(&self, area: Rect) -> [Rect; 3] {
        let chat_input_height = self.chat_input.height(area.width);
        Layout::vertical([
            Constraint::Fill(1),
            Constraint::Length(self.reasoning_status.height()),
            Constraint::Length(chat_input_height),
        ])
        .areas(area)
    }

    fn interrupt(&mut self) -> Effect {
        if self.chat_input.has_selection() {
            Effect::CopyToClipboard(self.chat_input.copy_selection())
        } else {
            Effect::Quit
        }
    }

    /// The message waits in the queue until the agent loop sends it, also between turns: only
    /// the agent loop knows whether a turn still runs.
    fn submit(&mut self) -> Option<Effect> {
        let text = self.chat_input.take_text()?;
        self.history.push_queued_message(text.clone());
        Some(Effect::Send(agent::Command::UserMessage(text)))
    }
}

/// The model has stopped reasoning once it answers or the request is over. A steer or a
/// failure with a queue ends the request, not the turn: the next request thinks again.
fn ends_reasoning(event: &AgentEvent) -> bool {
    matches!(
        event,
        AgentEvent::TextChunk(_)
            | AgentEvent::TurnDone
            | AgentEvent::TurnCancelled
            | AgentEvent::TurnFailed(_)
    )
}

impl Widget for &mut App {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let [history, reasoning_status, chat_input] = self.layout(area);

        self.history.render(history, buf);
        self.reasoning_status.render(reasoning_status, buf);
        self.chat_input.render(chat_input, buf);
    }
}

#[cfg(test)]
mod tests {
    use crossterm::event::{KeyCode, MouseEventKind};

    use super::*;
    use crate::test_support::{
        ctrl, key, left_click, mouse, render_to_buffer, render_to_text, rows, shift, type_text,
    };

    #[test]
    fn chat_input_sits_below_history() {
        let screen = render(&mut App::default());

        let history = screen
            .find("No messages yet")
            .expect("no history on screen");
        let chat_input = screen
            .find("Type a message")
            .expect("no chat input on screen");
        assert!(history < chat_input);
    }

    #[test]
    fn typing_goes_to_chat_input() {
        let mut app = App::default();

        type_text(|key| assert_eq!(app.handle_key(key), None), "Hello");

        assert!(render(&mut app).contains("Hello"));
    }

    #[test]
    fn enter_moves_the_message_to_history() {
        let mut app = App::default();
        type_text(|key| drop_effect(&mut app, key), "Hello");

        app.handle_key(key(KeyCode::Enter));

        let screen = render(&mut app);
        assert!(screen.contains("› Hello"));
        assert!(screen.contains("Type a message"));
    }

    #[test]
    fn enter_sends_the_message_to_the_agent_loop() {
        let mut app = App::default();
        type_text(|key| drop_effect(&mut app, key), "Hello");

        let effect = app.handle_key(key(KeyCode::Enter));

        assert_eq!(
            effect,
            Some(Effect::Send(agent::Command::UserMessage(
                "Hello".to_owned()
            )))
        );
    }

    #[test]
    fn enter_on_an_empty_chat_input_sends_nothing() {
        let mut app = App::default();

        assert_eq!(app.handle_key(key(KeyCode::Enter)), None);
    }

    #[test]
    fn escape_sends_cancel_to_the_agent_loop() {
        let mut app = App::default();

        let effect = app.handle_key(key(KeyCode::Esc));

        assert_eq!(effect, Some(Effect::Send(agent::Command::Cancel)));
    }

    #[test]
    fn a_message_waits_in_the_queue_until_the_agent_loop_sends_it() {
        let mut app = App::default();
        send(&mut app, "Hi");
        app.handle_agent_event(AgentEvent::TextChunk("Hel".to_owned()));

        queue(&mut app, "Again");
        let queued = render(&mut app);
        app.handle_agent_event(AgentEvent::TurnDone);
        app.handle_agent_event(AgentEvent::MessagesSent(vec!["Again".to_owned()]));

        assert!(
            queued.contains("› Again") && queued.contains("queued ·"),
            "{queued}"
        );
        let sent = render(&mut app);
        assert!(
            sent.contains("› Again") && !sent.contains("queued ·"),
            "{sent}"
        );
    }

    #[test]
    fn an_answer_to_queued_messages_starts_below_them() {
        let mut app = App::default();
        send(&mut app, "Hi");
        app.handle_agent_event(AgentEvent::TextChunk("First".to_owned()));
        queue(&mut app, "Again");

        app.handle_agent_event(AgentEvent::MessagesSent(vec!["Again".to_owned()]));
        app.handle_agent_event(AgentEvent::TextChunk("Second".to_owned()));

        let screen = render(&mut app);
        let first = screen.find("First").expect("no first answer");
        let message = screen.find("› Again").expect("no queued message");
        let second = screen.find("Second").expect("no second answer");
        assert!(first < message && message < second, "{screen}");
    }

    #[test]
    fn a_cancelled_turn_drops_the_unfinished_answer() {
        let mut app = App::default();
        send(&mut app, "Hi");
        app.handle_agent_event(AgentEvent::TextChunk("Unfinished".to_owned()));

        app.handle_agent_event(AgentEvent::TurnCancelled);

        assert!(!render(&mut app).contains("Unfinished"));
    }

    #[test]
    fn a_turn_cancelled_before_any_answer_shows_interrupted_below_the_message() {
        let mut app = App::default();
        send(&mut app, "Hi");

        app.handle_agent_event(AgentEvent::TurnCancelled);

        let screen = render(&mut app);
        let message = screen.find("› Hi").expect("no message");
        let interrupted = screen.find("⏹ Interrupted").expect("no interrupted line");
        assert!(message < interrupted, "{screen}");
    }

    #[test]
    fn a_steer_replaces_the_unfinished_answer_and_sends_the_queue() {
        let mut app = App::default();
        send(&mut app, "Hi");
        app.handle_agent_event(AgentEvent::TextChunk("Unfinished".to_owned()));
        queue(&mut app, "Instead");

        app.handle_agent_event(AgentEvent::TurnCancelled);
        app.handle_agent_event(AgentEvent::MessagesSent(vec!["Instead".to_owned()]));
        app.handle_agent_event(AgentEvent::TextChunk("Sure".to_owned()));

        let screen = render_to_text(&mut app, 60, 16);
        assert!(
            !screen.contains("Unfinished") && !screen.contains("queued ·"),
            "{screen}"
        );
        assert_in_order(&screen, &["› Hi", "⏹ Interrupted", "› Instead", "Sure"]);
    }

    #[test]
    fn a_failed_response_with_a_queue_shows_the_error_then_sends_the_queue() {
        let mut app = App::default();
        send(&mut app, "Hi");
        app.handle_agent_event(AgentEvent::TextChunk("Unfinished".to_owned()));
        queue(&mut app, "Also");

        app.handle_agent_event(AgentEvent::TurnFailed(ProviderError::Timeout));
        app.handle_agent_event(AgentEvent::MessagesSent(vec!["Also".to_owned()]));
        app.handle_agent_event(AgentEvent::TextChunk("Sure".to_owned()));

        let screen = render_to_text(&mut app, 60, 16);
        assert!(
            !screen.contains("Unfinished") && !screen.contains("queued ·"),
            "{screen}"
        );
        let error = ProviderError::Timeout.to_string();
        assert_in_order(&screen, &["› Hi", &error, "› Also", "Sure"]);
    }

    #[test]
    fn a_sent_message_shows_thinking_above_the_chat_input() {
        let mut app = App::default();

        send(&mut app, "Hi");

        let screen = render(&mut app);
        assert_in_order(&screen, &["› Hi", "• Thinking…", "Type a message"]);
    }

    #[test]
    fn the_status_line_shows_the_title_of_a_summary_part() {
        let mut app = App::default();
        send(&mut app, "Hi");

        reason(
            &mut app,
            &["**Calculating multiplication in Polish**\n\nThe user"],
        );

        let screen = render_wide(&mut app);
        assert!(
            screen.contains("• Calculating multiplication in Polish "),
            "{screen}"
        );
        assert!(!screen.contains("Thinking"), "{screen}");
    }

    #[test]
    fn the_next_summary_part_shows_its_title_instead() {
        let mut app = App::default();
        send(&mut app, "Hi");
        reason(&mut app, &["**Calculating** the product."]);

        reason(&mut app, &["**Checking the result**\n\nIt is 391."]);

        let screen = render_wide(&mut app);
        assert!(screen.contains("• Checking the result "), "{screen}");
        assert!(!screen.contains("Calculating"), "{screen}");
    }

    #[test]
    fn a_title_split_across_chunks_shows_once_it_is_closed() {
        let mut app = App::default();
        send(&mut app, "Hi");

        reason(&mut app, &["*", "*Calculating multi", "plication*"]);
        let before = render_wide(&mut app);
        app.handle_agent_event(AgentEvent::ReasoningSummaryChunk("*\n\nThe".to_owned()));

        assert!(before.contains("• Thinking…"), "{before}");
        let screen = render_wide(&mut app);
        assert!(screen.contains("• Calculating multiplication "), "{screen}");
    }

    #[test]
    fn answer_text_hides_the_status_line() {
        let mut app = App::default();
        send(&mut app, "Hi");
        reason(&mut app, &["**Calculating**"]);

        app.handle_agent_event(AgentEvent::TextChunk("391".to_owned()));

        let screen = render_wide(&mut app);
        assert!(!screen.contains('•'), "{screen}");
    }

    #[test]
    fn the_end_of_a_turn_hides_the_status_line() {
        let ends = [
            AgentEvent::TurnDone,
            AgentEvent::TurnCancelled,
            AgentEvent::TurnFailed(ProviderError::Timeout),
        ];
        for end in ends {
            let mut app = App::default();
            send(&mut app, "Hi");
            reason(&mut app, &["**Calculating**"]);

            app.handle_agent_event(end);

            let screen = render_wide(&mut app);
            assert!(!screen.contains('•'), "{screen}");
        }
    }

    #[test]
    fn a_message_queued_while_the_model_reasons_keeps_the_title() {
        let mut app = App::default();
        send(&mut app, "Hi");
        reason(&mut app, &["**Calculating**"]);

        queue(&mut app, "Also in English");

        let screen = render_wide(&mut app);
        assert!(screen.contains("• Calculating"), "{screen}");
    }

    #[test]
    fn the_request_for_queued_messages_shows_its_reasoning_again() {
        let mut app = App::default();
        send(&mut app, "Hi");
        queue(&mut app, "Why?");
        app.handle_agent_event(AgentEvent::TextChunk("391".to_owned()));
        app.handle_agent_event(AgentEvent::MessagesSent(vec!["Why?".to_owned()]));

        reason(&mut app, &["**Explaining**"]);

        let screen = render_wide(&mut app);
        assert!(screen.contains("• Explaining"), "{screen}");
    }

    #[test]
    fn a_steer_or_failure_with_a_queue_thinks_again_in_the_next_request() {
        let ends = [
            AgentEvent::TurnCancelled,
            AgentEvent::TurnFailed(ProviderError::Timeout),
        ];
        for end in ends {
            let mut app = App::default();
            send(&mut app, "Hi");
            reason(&mut app, &["**Calculating**"]);
            queue(&mut app, "Instead");

            app.handle_agent_event(end);
            let between = render_wide(&mut app);
            app.handle_agent_event(AgentEvent::MessagesSent(vec!["Instead".to_owned()]));

            assert!(!between.contains('•'), "{between}");
            let screen = render_wide(&mut app);
            assert!(screen.contains("• Thinking…"), "{screen}");
            assert!(!screen.contains("Calculating"), "{screen}");
        }
    }

    #[test]
    fn ctrl_c_quits_when_nothing_is_selected() {
        let mut app = App::default();
        type_text(|key| drop_effect(&mut app, key), "Hello");

        assert_eq!(app.handle_key(ctrl('c')), Some(Effect::Quit));
    }

    #[test]
    fn pressing_a_key_acts_and_releasing_it_does_nothing() {
        let mut app = App::default();
        let press = ctrl('c');
        let release = KeyEvent {
            kind: KeyEventKind::Release,
            ..press
        };

        assert_eq!(
            handle_terminal_event(&mut app, &Event::Key(press)),
            Some(Effect::Quit)
        );
        assert_eq!(handle_terminal_event(&mut app, &Event::Key(release)), None);
    }

    #[test]
    fn ctrl_c_copies_the_selection() {
        let mut app = App::default();
        type_text(|key| drop_effect(&mut app, key), "Hello");
        app.handle_key(shift(KeyCode::Left));
        app.handle_key(shift(KeyCode::Left));

        let effect = app.handle_key(ctrl('c'));

        assert_eq!(effect, Some(Effect::CopyToClipboard("lo".to_owned())));
    }

    #[test]
    fn ctrl_c_quits_while_an_answer_streams() {
        let mut app = App::default();
        send(&mut app, "Hi");
        app.handle_agent_event(AgentEvent::TextChunk("Hel".to_owned()));

        assert_eq!(app.handle_key(ctrl('c')), Some(Effect::Quit));
    }

    #[test]
    fn ctrl_c_copies_the_selection_while_an_answer_streams() {
        let mut app = App::default();
        send(&mut app, "Hi");
        app.handle_agent_event(AgentEvent::TextChunk("Hel".to_owned()));
        type_text(|key| drop_effect(&mut app, key), "Hello");
        app.handle_key(shift(KeyCode::Left));

        let effect = app.handle_key(ctrl('c'));

        assert_eq!(effect, Some(Effect::CopyToClipboard("o".to_owned())));
    }

    #[test]
    fn pasted_newlines_stay_in_the_chat_input() {
        let mut app = App::default();

        let effect = handle_terminal_event(&mut app, &Event::Paste("first\rsecond".to_owned()));
        assert_eq!(effect, None);

        let screen = render(&mut app);
        assert!(screen.contains("first"));
        assert!(screen.contains("second"));
        assert!(screen.contains("No messages yet"));
    }

    #[test]
    fn clicking_the_horse_plays_an_animation() {
        let mut app = App::default();
        let still = render_buffer(&mut app);

        let effect = handle_terminal_event(&mut app, &Event::Mouse(left_click(6, 3)));

        assert_eq!(effect, None);

        assert!(app.is_animating());
        assert_ne!(render_buffer(&mut app), still);
    }

    #[test]
    fn clicking_where_the_horse_was_after_it_scrolled_away_does_nothing() {
        let mut app = App::default();
        for _ in 0..10 {
            type_text(|key| drop_effect(&mut app, key), "Hello");
            app.handle_key(key(KeyCode::Enter));
        }

        app.handle_mouse(left_click(6, 3), SCREEN, Instant::now());

        assert!(!app.is_animating());
    }

    #[test]
    fn clicking_beside_the_horse_does_nothing() {
        let mut app = App::default();

        app.handle_mouse(left_click(40, 3), SCREEN, Instant::now());

        assert!(!app.is_animating());
    }

    #[test]
    fn page_up_and_page_down_scroll_the_history() {
        let mut app = app_with_messages(10);
        let newest = render(&mut app);

        app.handle_key(key(KeyCode::PageUp));
        let older = render(&mut app);
        app.handle_key(key(KeyCode::PageDown));

        assert!(!older.contains("message 9"), "{older}");
        assert_eq!(render(&mut app), newest);
    }

    #[test]
    fn the_wheel_scrolls_the_history_by_three_lines() {
        let mut app = app_with_messages(10);
        let newest = screen_rows(&mut app);

        app.handle_mouse(
            mouse(MouseEventKind::ScrollUp, 6, 3),
            SCREEN,
            Instant::now(),
        );
        let older = screen_rows(&mut app);
        app.handle_mouse(
            mouse(MouseEventKind::ScrollDown, 6, 3),
            SCREEN,
            Instant::now(),
        );

        assert_eq!(older.get(3), newest.first());
        assert_eq!(screen_rows(&mut app), newest);
    }

    const SCREEN: Rect = Rect::new(0, 0, 60, 12);

    fn render_buffer(app: &mut App) -> Buffer {
        render_to_buffer(app, SCREEN)
    }

    fn handle_terminal_event(app: &mut App, event: &Event) -> Option<Effect> {
        app.handle_terminal_event(event, SCREEN, Instant::now())
    }

    /// Enter, and the agent loop starts a turn with the message.
    fn send(app: &mut App, message: &str) {
        queue(app, message);
        app.handle_agent_event(AgentEvent::MessagesSent(vec![message.to_owned()]));
    }

    /// Enter during a turn: the agent loop keeps the message for its next request.
    fn queue(app: &mut App, message: &str) {
        type_text(|key| drop_effect(app, key), message);
        app.handle_key(key(KeyCode::Enter));
    }

    /// One summary part that streams in as `chunks`.
    fn reason(app: &mut App, chunks: &[&str]) {
        app.handle_agent_event(AgentEvent::ReasoningSummaryPartStarted);
        for chunk in chunks {
            app.handle_agent_event(AgentEvent::ReasoningSummaryChunk((*chunk).to_owned()));
        }
    }

    /// Wide enough for a whole title on one row.
    fn render_wide(app: &mut App) -> String {
        render_to_text(app, 60, 10)
    }

    fn assert_in_order(screen: &str, texts: &[&str]) {
        let positions: Vec<Option<usize>> = texts.iter().map(|text| screen.find(text)).collect();
        assert!(
            positions.iter().all(Option::is_some) && positions.is_sorted(),
            "expected {texts:?} in this order:\n{screen}"
        );
    }

    fn drop_effect(app: &mut App, key: KeyEvent) {
        assert_eq!(app.handle_key(key), None);
    }

    fn render(app: &mut App) -> String {
        render_to_text(app, 30, 10)
    }

    fn screen_rows(app: &mut App) -> Vec<String> {
        rows(&render(app), 30)
    }

    fn app_with_messages(count: usize) -> App {
        let mut app = App::default();
        for number in 0..count {
            send(&mut app, &format!("message {number}"));
        }
        app
    }
}
