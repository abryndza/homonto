use std::time::Instant;

use homonto::agent::{AgentEvent, PermissionRequest};
use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Layout, Margin, Rect},
    widgets::Widget,
};

use crate::{
    components::{ChatInput, SIDE_PADDING, StatusLine, Timeline},
    kit::{Clock, Handled},
    terminal::Input,
};

/// What the event loop has to do after the app handled an input.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Effect {
    Quit,
    CopyToClipboard(String),
    SendMessage(String),
    Cancel,
}

#[derive(Default)]
pub(crate) struct App {
    timeline: Timeline,
    chat_input: ChatInput,
    status_line: StatusLine,
}

impl App {
    pub(crate) fn handle(&mut self, input: Input, now: Instant) -> Option<Effect> {
        match input {
            Input::Interrupt => return Some(self.interrupt()),
            // Only the timeline reacts to clicks.
            Input::Click(position) => self.timeline.click(position, now),
            Input::Scroll(scroll) => self.timeline.scroll(scroll),
            // The redraw that follows every input is enough.
            Input::Resize => {}
            key @ (Input::Submit
            | Input::Cancel
            | Input::InsertNewline
            | Input::Key(_)
            | Input::Paste(_)) => return self.key(key, now),
        }
        None
    }

    /// The timeline goes first: an open question takes the keys before the chat input.
    fn key(&mut self, key: Input, now: Instant) -> Option<Effect> {
        if self.timeline.key(&key, now) == Handled::Consumed {
            return None;
        }

        match key {
            Input::Submit => return self.submit(),
            Input::Cancel => return Some(Effect::Cancel),
            Input::InsertNewline => self.chat_input.insert_newline(),
            Input::Key(key) => self.chat_input.handle_key(key),
            Input::Paste(text) => self.chat_input.insert_text(&text),
            // Not keys: `handle` takes them.
            Input::Interrupt | Input::Click(_) | Input::Scroll(_) | Input::Resize => {}
        }
        None
    }

    pub(crate) fn handle_agent_event(&mut self, event: AgentEvent) {
        if let AgentEvent::Usage(usage) = &event {
            self.status_line.add(usage);
        }
        self.timeline.handle_agent_event(event);
    }

    pub(crate) fn open_question(&mut self, request: PermissionRequest) {
        self.timeline.open_question(request);
    }

    pub(crate) fn has_question(&self) -> bool {
        self.timeline.has_question()
    }

    /// Finishes when nobody waits for the answer to the open question any more, never without a
    /// question. Dropping the future loses nothing.
    pub(crate) async fn question_abandoned(&mut self) {
        self.timeline.question_abandoned().await;
    }

    pub(crate) fn close_question(&mut self) {
        self.timeline.close_question();
    }

    /// Animations drawn now ask `clock` to draw again when they move.
    pub(crate) fn draw(&mut self, area: Rect, buf: &mut Buffer, clock: &mut Clock) {
        let [timeline, chat_input, status_line] = self.layout(area);

        self.timeline.draw(timeline, buf, clock);
        self.chat_input.render(chat_input, buf);
        self.status_line.render(status_line, buf);
    }

    fn layout(&self, area: Rect) -> [Rect; 3] {
        let chat_input_height = self.chat_input.height(area.width);
        let [timeline, chat_input, status_line] = Layout::vertical([
            Constraint::Fill(1),
            Constraint::Length(chat_input_height),
            Constraint::Length(1),
        ])
        .areas(area);

        // The chat input pads its own text, inside the borders.
        let padded = |area: Rect| area.inner(Margin::new(SIDE_PADDING, 0));
        [padded(timeline), chat_input, padded(status_line)]
    }

    fn interrupt(&mut self) -> Effect {
        if self.chat_input.has_selection() {
            Effect::CopyToClipboard(self.chat_input.copy_selection())
        } else {
            Effect::Quit
        }
    }

    fn submit(&mut self) -> Option<Effect> {
        self.chat_input.take_text().map(Effect::SendMessage)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use crossterm::event::KeyCode;
    use futures_util::FutureExt;
    use homonto::{agent::Answer, provider::Usage, tool::Preview};
    use ratatui::layout::Position;
    use tokio::sync::oneshot::Receiver;

    use super::*;
    use crate::{
        terminal::Scroll,
        test_support::{
            draw_to_buffer, permission_request, render_to_buffer, render_to_text, rows, shift,
            type_text,
        },
    };

    /// Draws at the current time, for tests that don't look at animations.
    impl Widget for &mut App {
        fn render(self, area: Rect, buf: &mut Buffer) {
            let now = Instant::now();
            self.draw(area, buf, &mut Clock::new(now, now));
        }
    }

    #[test]
    fn chat_input_sits_below_timeline() {
        let screen = render(&mut App::default());

        let timeline = screen
            .find("No messages yet")
            .expect("no timeline on screen");
        let chat_input = screen
            .find("Type a message")
            .expect("no chat input on screen");
        assert!(timeline < chat_input);
    }

    #[test]
    fn typing_goes_to_chat_input() {
        let mut app = App::default();

        type_hello(&mut app);

        assert!(render(&mut app).contains("Hello"));
    }

    #[test]
    fn message_sent_by_the_agent_shows_in_timeline() {
        let mut app = App::default();

        app.handle_agent_event(AgentEvent::UserMessageSent("Hello".to_owned()));

        assert!(render(&mut app).contains("› Hello"));
    }

    #[test]
    fn submit_sends_the_message_to_the_agent() {
        let mut app = App::default();
        type_hello(&mut app);

        let effect = handle(&mut app, Input::Submit);

        assert_eq!(effect, Some(Effect::SendMessage("Hello".to_owned())));
    }

    #[test]
    fn submit_empties_the_chat_input() {
        let mut app = App::default();
        type_hello(&mut app);

        handle(&mut app, Input::Submit);

        assert!(render(&mut app).contains("Type a message"));
    }

    #[test]
    fn submit_sends_nothing_when_the_input_is_empty() {
        let mut app = App::default();

        assert_eq!(handle(&mut app, Input::Submit), None);
    }

    #[test]
    fn cancel_goes_to_the_agent_and_keeps_the_typed_text() {
        let mut app = App::default();
        type_hello(&mut app);

        let effect = handle(&mut app, Input::Cancel);

        assert_eq!(effect, Some(Effect::Cancel));
        assert!(render(&mut app).contains("Hello"));
    }

    #[test]
    fn interrupt_quits_when_nothing_is_selected() {
        let mut app = App::default();
        type_hello(&mut app);

        assert_eq!(handle(&mut app, Input::Interrupt), Some(Effect::Quit));
    }

    #[test]
    fn interrupt_copies_the_selection() {
        let mut app = App::default();
        type_hello(&mut app);
        handle(&mut app, Input::Key(shift(KeyCode::Left)));
        handle(&mut app, Input::Key(shift(KeyCode::Left)));

        let effect = handle(&mut app, Input::Interrupt);

        assert_eq!(effect, Some(Effect::CopyToClipboard("lo".to_owned())));
    }

    #[test]
    fn pasted_newlines_stay_in_the_chat_input() {
        let mut app = App::default();

        handle(&mut app, Input::Paste("first\rsecond".to_owned()));

        let screen = render(&mut app);
        assert!(screen.contains("first"));
        assert!(screen.contains("second"));
        assert!(screen.contains("No messages yet"));
    }

    #[test]
    fn clicking_the_horse_plays_an_animation() {
        let mut app = App::default();
        let still = render_buffer(&mut app);

        handle(&mut app, Input::Click(Position::new(6, 3)));

        assert!(draw_at(&mut app, Instant::now()).is_some());
        assert_ne!(render_buffer(&mut app), still);
    }

    #[test]
    fn clicking_where_the_horse_was_after_it_scrolled_away_does_nothing() {
        let mut app = App::default();
        for _ in 0..10 {
            app.handle_agent_event(AgentEvent::UserMessageSent("Hello".to_owned()));
        }
        app.handle_agent_event(AgentEvent::TurnDone);
        render_buffer(&mut app);

        handle(&mut app, Input::Click(Position::new(6, 3)));

        assert_eq!(draw_at(&mut app, Instant::now()), None);
    }

    #[test]
    fn clicking_beside_the_horse_does_nothing() {
        let mut app = App::default();
        render_buffer(&mut app);

        handle(&mut app, Input::Click(Position::new(40, 3)));

        assert_eq!(draw_at(&mut app, Instant::now()), None);
    }

    #[test]
    fn a_page_is_as_high_as_the_timeline() {
        let mut app = app_with_messages(10);
        let newest = timeline_rows(&mut app);

        handle(&mut app, Input::Scroll(Scroll::PageUp));
        let older = timeline_rows(&mut app);
        handle(&mut app, Input::Scroll(Scroll::PageDown));

        // The blank line between the two messages is the first row of the newest page.
        assert_eq!(older.last().map(String::as_str), Some(" › message 5"));
        assert_eq!(newest.get(1).map(String::as_str), Some(" › message 6"));
        assert_eq!(timeline_rows(&mut app), newest);
    }

    #[test]
    fn the_wheel_scrolls_the_timeline_by_one_row() {
        let mut app = app_with_messages(10);
        let newest = timeline_rows(&mut app);

        handle(&mut app, Input::Scroll(Scroll::WheelUp));
        let older = timeline_rows(&mut app);
        handle(&mut app, Input::Scroll(Scroll::WheelDown));

        assert_eq!(older.get(1), newest.first());
        assert_eq!(older.get(2), newest.get(1));
        assert_eq!(timeline_rows(&mut app), newest);
    }

    #[test]
    fn enter_on_a_question_does_not_send_the_typed_message() {
        let mut app = App::default();
        type_hello(&mut app);
        let (mut answer, drawn) = ask(&mut app);

        let effect = app.handle(Input::Submit, drawn + Duration::from_millis(500));

        assert_eq!(effect, None);
        assert_eq!(answer.try_recv(), Ok(Answer::Approved));
        assert!(render(&mut app).contains("Hello"));
    }

    #[test]
    fn escape_on_a_question_does_not_cancel_the_turn() {
        let mut app = App::default();
        let (mut answer, _) = ask(&mut app);

        let effect = handle(&mut app, Input::Cancel);

        assert_eq!(effect, None);
        assert_eq!(answer.try_recv(), Ok(Answer::Refused));
    }

    #[test]
    fn letters_do_not_reach_the_chat_input_during_a_question() {
        let mut app = App::default();
        let (_answer, _) = ask(&mut app);

        type_hello(&mut app);

        assert!(!render(&mut app).contains("Hello"));
    }

    #[test]
    fn interrupt_quits_during_a_question() {
        let mut app = App::default();
        let (_answer, _) = ask(&mut app);

        assert_eq!(handle(&mut app, Input::Interrupt), Some(Effect::Quit));
    }

    #[test]
    fn a_question_nobody_waits_for_is_closed() {
        let mut app = App::default();
        assert!(app.question_abandoned().now_or_never().is_none());

        let (answer, _) = ask(&mut app);
        assert!(app.question_abandoned().now_or_never().is_none());

        drop(answer);
        assert!(app.question_abandoned().now_or_never().is_some());
        app.close_question();
        assert!(!render(&mut app).contains("Yes (Enter)"));
    }

    #[test]
    fn the_status_line_under_the_chat_input_shows_the_context_and_the_session_tokens() {
        let mut app = App::default();

        app.handle_agent_event(AgentEvent::Usage(usage(1_000, 200)));
        app.handle_agent_event(AgentEvent::Usage(usage(1_500, 300)));

        let screen = screen_rows(&mut app);
        let chat_input = screen.iter().position(|row| row.contains("Type a message"));
        assert!(chat_input < Some(screen.len() - 1), "{screen:#?}");
        assert_eq!(
            screen.last().map(|row| row.trim()),
            Some("context 1 500 · session 3 000 tokens")
        );
    }

    #[test]
    fn the_status_line_is_empty_before_the_first_response() {
        let mut app = App::default();

        let screen = screen_rows(&mut app);

        assert_eq!(screen.last().map(String::as_str), Some(""));
    }

    #[test]
    fn the_chat_leaves_the_first_and_the_last_column_empty() {
        let mut app = App::default();
        app.handle_agent_event(AgentEvent::UserMessageSent("x".repeat(200)));
        app.handle_agent_event(AgentEvent::Usage(usage(1_000, 200)));
        type_text(|key| app.chat_input.handle_key(key), &"y".repeat(100));

        let buf = render_buffer(&mut app);

        let rows = buffer_rows(&buf);
        for row in rows.iter().filter(|row| !is_border(row)) {
            assert_eq!(row.first().map(String::as_str), Some(" "), "{rows:#?}");
            assert_eq!(row.last().map(String::as_str), Some(" "), "{rows:#?}");
        }
    }

    #[test]
    fn the_chat_input_borders_reach_both_edges() {
        let mut app = App::default();

        let buf = render_buffer(&mut app);

        assert_eq!(
            buffer_rows(&buf)
                .iter()
                .filter(|row| is_border(row))
                .count(),
            2
        );
    }

    /// The cells of `buf`, row after row.
    fn buffer_rows(buf: &Buffer) -> Vec<Vec<String>> {
        buf.content()
            .chunks(usize::from(buf.area.width))
            .map(|row| row.iter().map(|cell| cell.symbol().to_owned()).collect())
            .collect()
    }

    /// A row of the chat input's border, from one edge of the screen to the other.
    fn is_border(row: &[String]) -> bool {
        row.iter().all(|symbol| symbol == "─")
    }

    fn usage(input_tokens: u64, output_tokens: u64) -> Usage {
        Usage {
            input_tokens,
            output_tokens,
            ..Usage::default()
        }
    }

    /// Opens a question and draws it. Returns where its answer arrives, and when it was drawn.
    fn ask(app: &mut App) -> (Receiver<Answer>, Instant) {
        let (request, answer) = permission_request("edit README.md", Preview::None);
        app.open_question(request);
        let drawn = Instant::now();
        draw_at(app, drawn);
        (answer, drawn)
    }

    /// The timeline gets 9 rows, under them the chat input and the status line.
    const SCREEN: Rect = Rect::new(0, 0, 60, 13);

    fn app_with_messages(count: usize) -> App {
        let mut app = App::default();
        for number in 0..count {
            app.handle_agent_event(AgentEvent::UserMessageSent(format!("message {number}")));
        }
        app.handle_agent_event(AgentEvent::TurnDone);
        app
    }

    /// The rows of the screen above the chat input.
    fn timeline_rows(app: &mut App) -> Vec<String> {
        let [timeline, ..] = app.layout(SCREEN);
        let mut screen = screen_rows(app);
        screen.truncate(usize::from(timeline.height));
        screen
    }

    fn screen_rows(app: &mut App) -> Vec<String> {
        rows(
            &render_to_text(app, SCREEN.width, SCREEN.height),
            usize::from(SCREEN.width),
        )
    }

    fn render_buffer(app: &mut App) -> Buffer {
        render_to_buffer(app, SCREEN)
    }

    fn type_hello(app: &mut App) {
        type_text(
            |key| assert_eq!(handle(app, Input::Key(key)), None),
            "Hello",
        );
    }

    fn handle(app: &mut App, input: Input) -> Option<Effect> {
        app.handle(input, Instant::now())
    }

    /// Draws on `SCREEN` at `now`. Returns when the app asks to be drawn again.
    fn draw_at(app: &mut App, now: Instant) -> Option<Instant> {
        let mut clock = Clock::new(now, now);
        draw_to_buffer(SCREEN, |area, buf| app.draw(area, buf, &mut clock));
        clock.next_redraw()
    }

    fn render(app: &mut App) -> String {
        render_to_text(app, 30, 10)
    }
}
