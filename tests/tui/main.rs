use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use harness::{
    agent::{Event, TurnError},
    provider::{ProviderError, Usage},
    tui::{App, NewTurn, Status, ToolState, ViewMessage, draw},
};
use ratatui::{Terminal, backend::TestBackend};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn type_text(app: &mut App, text: &str) {
    for character in text.chars() {
        app.handle_key(key(KeyCode::Char(character)));
    }
}

/// The message of the turn the key started, if it started one.
fn sent(new_turn: Option<NewTurn>) -> Option<String> {
    new_turn.map(|turn| turn.user_message)
}

fn user(text: &str) -> ViewMessage {
    ViewMessage::User(text.to_owned())
}

fn assistant(text: &str, streaming: bool) -> ViewMessage {
    ViewMessage::Assistant {
        text: text.to_owned(),
        streaming,
    }
}

#[test]
fn enter_when_idle_sends_the_typed_message_and_shows_it() -> TestResult {
    let mut app = App::default();
    type_text(&mut app, "Hi");

    let command = app.handle_key(key(KeyCode::Enter));

    assert_eq!(sent(command), Some("Hi".to_owned()));
    assert_eq!(app.messages(), [user("Hi")]);
    assert_eq!(app.input(), "");
    assert_eq!(app.status(), Status::Streaming);
    Ok(())
}

fn error(text: &str) -> ViewMessage {
    ViewMessage::Error(text.to_owned())
}

fn chunk(text: &str) -> Event {
    Event::TextChunk(text.to_owned())
}

fn turn_done() -> Event {
    Event::TurnDone {
        usage: Usage {
            input_tokens: 10,
            output_tokens: 5,
            reasoning_tokens: 0,
        },
    }
}

fn app_waiting_for_answer() -> App {
    let mut app = App::default();
    type_text(&mut app, "Hi");
    app.handle_key(key(KeyCode::Enter));
    app
}

#[test]
fn chunks_grow_one_assistant_message() -> TestResult {
    let mut app = app_waiting_for_answer();

    app.apply_event(chunk("Hel"));
    app.apply_event(chunk("lo"));

    assert_eq!(app.messages(), [user("Hi"), assistant("Hello", true)]);
    Ok(())
}

#[test]
fn turn_done_finishes_the_assistant_message_and_goes_idle() -> TestResult {
    let mut app = app_waiting_for_answer();
    app.apply_event(chunk("Hello"));

    app.apply_event(turn_done());

    assert_eq!(app.messages(), [user("Hi"), assistant("Hello", false)]);
    assert_eq!(app.status(), Status::Idle);
    Ok(())
}

#[test]
fn follow_up_after_an_answer_starts_a_new_assistant_message() -> TestResult {
    let mut app = app_waiting_for_answer();
    app.apply_event(chunk("Hello"));
    app.apply_event(turn_done());
    type_text(&mut app, "More");

    let command = app.handle_key(key(KeyCode::Enter));
    app.apply_event(chunk("Sure"));

    assert_eq!(sent(command), Some("More".to_owned()));
    assert_eq!(
        app.messages(),
        [
            user("Hi"),
            assistant("Hello", false),
            user("More"),
            assistant("Sure", true),
        ]
    );
    Ok(())
}

#[test]
fn enter_while_streaming_sends_nothing_and_keeps_the_input() -> TestResult {
    let mut app = app_waiting_for_answer();
    type_text(&mut app, "Wait");

    let command = app.handle_key(key(KeyCode::Enter));

    assert!(command.is_none());
    assert_eq!(app.input(), "Wait");
    assert_eq!(app.messages(), [user("Hi")]);
    Ok(())
}

#[test]
fn enter_with_empty_input_sends_nothing() -> TestResult {
    let mut app = App::default();

    let command = app.handle_key(key(KeyCode::Enter));

    assert!(command.is_none());
    assert_eq!(app.messages(), []);
    assert_eq!(app.status(), Status::Idle);
    Ok(())
}

#[test]
fn backspace_removes_the_last_typed_character() -> TestResult {
    let mut app = App::default();
    type_text(&mut app, "Hix");

    app.handle_key(key(KeyCode::Backspace));

    assert_eq!(app.input(), "Hi");
    Ok(())
}

#[test]
fn escape_quits() -> TestResult {
    let mut app = App::default();
    assert!(!app.should_quit());

    app.handle_key(key(KeyCode::Esc));

    assert!(app.should_quit());
    Ok(())
}

#[test]
fn turn_failed_removes_the_unfinished_answer_shows_the_error_and_goes_idle() -> TestResult {
    let mut app = app_waiting_for_answer();
    app.apply_event(chunk("Hel"));

    app.apply_event(Event::TurnFailed(TurnError::Provider(
        ProviderError::RateLimited("slow down".to_owned()),
    )));

    assert_eq!(
        app.messages(),
        [user("Hi"), error("rate limited: slow down")]
    );
    assert_eq!(app.status(), Status::Idle);
    Ok(())
}

fn ctrl_c() -> KeyEvent {
    KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL)
}

#[test]
fn ctrl_c_while_streaming_cancels_the_turn_and_leaves_the_view_unchanged() -> TestResult {
    let mut app = App::default();
    type_text(&mut app, "Hi");
    let turn = app
        .handle_key(key(KeyCode::Enter))
        .ok_or("Enter started no turn")?;
    app.apply_event(chunk("Hel"));

    let command = app.handle_key(ctrl_c());

    assert!(command.is_none());
    assert!(turn.cancel.is_cancelled());
    assert_eq!(app.messages(), [user("Hi"), assistant("Hel", true)]);
    assert_eq!(app.status(), Status::Streaming);
    assert_eq!(app.input(), "");
    Ok(())
}

#[test]
fn turn_cancelled_removes_the_partial_answer_and_shows_the_notice() -> TestResult {
    let mut app = app_waiting_for_answer();
    app.apply_event(chunk("Hel"));
    app.handle_key(ctrl_c());

    app.apply_event(Event::TurnCancelled);

    assert_eq!(app.messages(), [user("Hi"), ViewMessage::Interrupted]);
    assert_eq!(app.status(), Status::Idle);
    Ok(())
}

#[test]
fn turn_failed_before_any_chunk_keeps_earlier_answers() -> TestResult {
    let mut app = app_waiting_for_answer();
    app.apply_event(chunk("Hello"));
    app.apply_event(turn_done());
    type_text(&mut app, "More");
    app.handle_key(key(KeyCode::Enter));

    app.apply_event(Event::TurnFailed(TurnError::Provider(
        ProviderError::Timeout,
    )));

    assert_eq!(
        app.messages(),
        [
            user("Hi"),
            assistant("Hello", false),
            user("More"),
            error("no data from the model within the idle timeout"),
        ]
    );
    Ok(())
}

#[test]
fn chunks_between_ctrl_c_and_turn_cancelled_leave_no_text() -> TestResult {
    let mut app = app_waiting_for_answer();
    app.handle_key(ctrl_c());
    app.apply_event(chunk("late"));

    app.apply_event(Event::TurnCancelled);

    assert_eq!(app.messages(), [user("Hi"), ViewMessage::Interrupted]);
    Ok(())
}

#[test]
fn after_a_failed_turn_the_next_message_is_sent() -> TestResult {
    let mut app = app_waiting_for_answer();
    app.apply_event(Event::TurnFailed(TurnError::Provider(
        ProviderError::Timeout,
    )));
    type_text(&mut app, "Retry");

    let command = app.handle_key(key(KeyCode::Enter));

    assert_eq!(sent(command), Some("Retry".to_owned()));
    Ok(())
}

#[test]
fn ctrl_c_when_idle_cancels_nothing() -> TestResult {
    let mut app = App::default();
    type_text(&mut app, "Hi");
    let turn = app
        .handle_key(key(KeyCode::Enter))
        .ok_or("Enter started no turn")?;
    app.apply_event(turn_done());

    let command = app.handle_key(ctrl_c());

    assert!(command.is_none());
    assert!(!turn.cancel.is_cancelled());
    assert_eq!(app.input(), "");
    Ok(())
}

#[test]
fn up_scrolls_the_history_back_and_down_returns() -> TestResult {
    let mut app = App::default();
    assert_eq!(app.scroll_back(), 0);

    app.handle_key(key(KeyCode::Up));
    app.handle_key(key(KeyCode::Up));
    assert_eq!(app.scroll_back(), 2);

    app.handle_key(key(KeyCode::Down));
    assert_eq!(app.scroll_back(), 1);
    Ok(())
}

#[test]
fn down_at_the_bottom_stays_at_the_bottom() -> TestResult {
    let mut app = App::default();

    app.handle_key(key(KeyCode::Down));

    assert_eq!(app.scroll_back(), 0);
    Ok(())
}

#[test]
fn page_keys_scroll_by_a_page() -> TestResult {
    let mut app = App::default();

    app.handle_key(key(KeyCode::PageUp));
    let one_page = app.scroll_back();
    app.handle_key(key(KeyCode::PageUp));
    assert_eq!(app.scroll_back(), 2 * one_page);

    app.handle_key(key(KeyCode::PageDown));
    assert_eq!(app.scroll_back(), one_page);
    assert!(one_page > 1);
    Ok(())
}

#[test]
fn scrolling_works_while_an_answer_streams() -> TestResult {
    let mut app = app_waiting_for_answer();
    app.apply_event(chunk("Hel"));

    app.handle_key(key(KeyCode::Up));
    app.apply_event(chunk("lo"));

    assert_eq!(app.scroll_back(), 1);
    assert_eq!(app.messages(), [user("Hi"), assistant("Hello", true)]);
    Ok(())
}

#[test]
fn scrolling_does_not_touch_the_input() -> TestResult {
    let mut app = App::default();
    type_text(&mut app, "Hi");

    app.handle_key(key(KeyCode::Up));

    assert_eq!(app.input(), "Hi");
    Ok(())
}

#[test]
fn sending_a_message_jumps_back_to_the_bottom() -> TestResult {
    let mut app = App::default();
    type_text(&mut app, "Hi");
    app.handle_key(key(KeyCode::Up));

    app.handle_key(key(KeyCode::Enter));

    assert_eq!(app.scroll_back(), 0);
    Ok(())
}

#[test]
fn scroll_is_limited_to_the_history_length() -> TestResult {
    let mut app = App::default();
    for _ in 0..5 {
        app.handle_key(key(KeyCode::Up));
    }

    app.limit_scroll(3);

    assert_eq!(app.scroll_back(), 3);
    Ok(())
}

#[test]
fn control_and_alt_chords_do_not_type_letters() -> TestResult {
    let mut app = App::default();

    app.handle_key(KeyEvent::new(KeyCode::Char('a'), KeyModifiers::CONTROL));
    app.handle_key(KeyEvent::new(KeyCode::Char('b'), KeyModifiers::ALT));
    app.handle_key(KeyEvent::new(KeyCode::Char('C'), KeyModifiers::SHIFT));

    assert_eq!(app.input(), "C");
    Ok(())
}

fn ctrl_o() -> KeyEvent {
    KeyEvent::new(KeyCode::Char('o'), KeyModifiers::CONTROL)
}

fn started(call_id: &str, description: &str) -> Event {
    Event::ToolStarted {
        call_id: call_id.to_owned(),
        description: description.to_owned(),
    }
}

fn finished(call_id: &str, result: Result<&str, &str>) -> Event {
    Event::ToolFinished {
        call_id: call_id.to_owned(),
        result: result.map(str::to_owned).map_err(str::to_owned),
    }
}

fn tool_call(call_id: &str, description: &str, state: ToolState) -> ViewMessage {
    ViewMessage::ToolCall {
        call_id: call_id.to_owned(),
        description: description.to_owned(),
        state,
        expanded: false,
    }
}

#[test]
fn a_started_call_is_shown_as_running() -> TestResult {
    let mut app = app_waiting_for_answer();

    app.apply_event(started("c1", "read a.txt"));

    assert_eq!(
        app.messages(),
        [
            user("Hi"),
            tool_call("c1", "read a.txt", ToolState::Running)
        ]
    );
    Ok(())
}

#[test]
fn a_finished_call_is_updated_in_place_by_its_call_id() -> TestResult {
    let mut app = app_waiting_for_answer();
    app.apply_event(started("c1", "read a.txt"));
    app.apply_event(started("c2", "read b.txt"));

    app.apply_event(finished("c2", Ok("1\tb")));

    assert_eq!(
        app.messages()[1..],
        [
            tool_call("c1", "read a.txt", ToolState::Running),
            tool_call("c2", "read b.txt", ToolState::Done("1\tb".to_owned())),
        ]
    );
    Ok(())
}

#[test]
fn a_failed_call_keeps_its_error_text() -> TestResult {
    let mut app = app_waiting_for_answer();
    app.apply_event(started("c1", "read a.txt"));

    app.apply_event(finished("c1", Err("file not found: a.txt")));

    assert_eq!(
        app.messages()[1],
        tool_call(
            "c1",
            "read a.txt",
            ToolState::Failed("file not found: a.txt".to_owned())
        )
    );
    Ok(())
}

#[test]
fn text_after_a_call_starts_a_new_part_and_the_text_before_is_closed() -> TestResult {
    let mut app = app_waiting_for_answer();
    app.apply_event(chunk("Let me look."));
    app.apply_event(started("c1", "read a.txt"));
    app.apply_event(finished("c1", Ok("1\ta")));
    app.apply_event(chunk("It says a."));

    assert_eq!(
        app.messages()[1..],
        [
            assistant("Let me look.", false),
            tool_call("c1", "read a.txt", ToolState::Done("1\ta".to_owned())),
            assistant("It says a.", true),
        ]
    );
    Ok(())
}

#[test]
fn cancel_turns_running_calls_into_aborted_and_keeps_finished_ones() -> TestResult {
    let mut app = app_waiting_for_answer();
    app.apply_event(started("c1", "read a.txt"));
    app.apply_event(finished("c1", Ok("1\ta")));
    app.apply_event(started("c2", "read b.txt"));

    app.apply_event(Event::TurnCancelled);

    assert_eq!(
        app.messages()[1..3],
        [
            tool_call("c1", "read a.txt", ToolState::Done("1\ta".to_owned())),
            tool_call("c2", "read b.txt", ToolState::Aborted),
        ]
    );
    Ok(())
}

#[test]
fn a_failed_turn_turns_running_calls_into_aborted() -> TestResult {
    let mut app = app_waiting_for_answer();
    app.apply_event(started("c1", "read a.txt"));

    app.apply_event(Event::TurnFailed(TurnError::Provider(
        ProviderError::StreamClosed,
    )));

    assert_eq!(
        app.messages()[1],
        tool_call("c1", "read a.txt", ToolState::Aborted)
    );
    Ok(())
}

#[test]
fn a_tool_panic_shows_the_error_of_the_failed_turn() -> TestResult {
    let mut app = app_waiting_for_answer();

    app.apply_event(Event::TurnFailed(TurnError::ToolPanicked));

    assert_eq!(app.messages()[1], error("a tool crashed (internal error)"));
    Ok(())
}

#[test]
fn ctrl_o_does_not_type_a_letter() -> TestResult {
    let mut app = App::default();

    let command = app.handle_key(ctrl_o());

    assert!(command.is_none());
    assert_eq!(app.input(), "");
    Ok(())
}

fn rendered(app: &App) -> Result<String, Box<dyn std::error::Error>> {
    let mut terminal = Terminal::new(TestBackend::new(60, 20))?;
    terminal.draw(|frame| {
        draw(frame, app);
    })?;
    Ok(terminal.backend().to_string())
}

fn app_with_finished_read(output: &str) -> App {
    let mut app = app_waiting_for_answer();
    app.apply_event(started("c1", "read a.txt"));
    app.apply_event(finished("c1", Ok(output)));
    app
}

#[test]
fn a_done_call_shows_the_number_of_lines_and_hides_the_output() -> TestResult {
    let app = app_with_finished_read("1\tfirst\n2\tsecond");

    let screen = rendered(&app)?;

    assert!(screen.contains("read a.txt"));
    assert!(screen.contains("2 lines"));
    assert!(!screen.contains("second"));
    Ok(())
}

#[test]
fn ctrl_o_shows_and_hides_the_output_of_a_done_call() -> TestResult {
    let mut app = app_with_finished_read("1\tfirst\n2\tsecond");

    app.handle_key(ctrl_o());
    let expanded = rendered(&app)?;
    app.handle_key(ctrl_o());
    let collapsed = rendered(&app)?;

    assert!(expanded.contains("second"));
    assert!(!collapsed.contains("second"));
    Ok(())
}

#[test]
fn a_failed_call_shows_its_error_without_expanding() -> TestResult {
    let mut app = app_waiting_for_answer();
    app.apply_event(started("c1", "read a.txt"));
    app.apply_event(finished("c1", Err("file not found: a.txt")));

    let screen = rendered(&app)?;

    assert!(screen.contains("file not found: a.txt"));
    Ok(())
}

#[test]
fn control_characters_in_descriptions_outputs_and_errors_are_filtered() -> TestResult {
    let mut app = app_waiting_for_answer();
    app.apply_event(started("c1", "read \u{1b}[31mevil"));
    app.apply_event(finished("c1", Ok("1\tout\u{1b}[2Jput")));
    app.apply_event(started("c2", "read b"));
    app.apply_event(finished("c2", Err("bad\u{7}error")));
    app.handle_key(ctrl_o());

    let screen = rendered(&app)?;

    assert!(!screen.contains('\u{1b}'));
    assert!(!screen.contains('\u{7}'));
    assert!(screen.contains("[31mevil"));
    assert!(screen.contains("[2Jput"));
    assert!(screen.contains("baderror"));
    Ok(())
}

#[test]
fn the_status_line_mentions_ctrl_o() -> TestResult {
    let app = App::default();

    assert!(rendered(&app)?.contains("Ctrl+O"));
    Ok(())
}

fn app_with_two_finished_reads() -> App {
    let mut app = app_with_finished_read("1\tfirst\n2\tsecond");
    app.apply_event(started("c2", "read b.txt"));
    app.apply_event(finished("c2", Ok("1\tthird\n2\tfourth")));
    app
}

#[test]
fn ctrl_o_expands_all_calls_and_then_collapses_all() -> TestResult {
    let mut app = app_with_two_finished_reads();

    app.handle_key(ctrl_o());
    let expanded = rendered(&app)?;
    app.handle_key(ctrl_o());
    let collapsed = rendered(&app)?;

    assert!(expanded.contains("second") && expanded.contains("fourth"));
    assert!(!collapsed.contains("second") && !collapsed.contains("fourth"));
    Ok(())
}

#[test]
fn ctrl_o_expands_all_when_only_some_calls_are_expanded() -> TestResult {
    let mut app = app_with_finished_read("1\tfirst\n2\tsecond");
    app.handle_key(ctrl_o());
    app.apply_event(started("c2", "read b.txt"));
    app.apply_event(finished("c2", Ok("1\tthird\n2\tfourth")));

    app.handle_key(ctrl_o());

    let screen = rendered(&app)?;
    assert!(screen.contains("second") && screen.contains("fourth"));
    Ok(())
}

#[test]
fn a_new_call_starts_collapsed_after_ctrl_o() -> TestResult {
    let mut app = app_with_finished_read("1\tfirst\n2\tsecond");
    app.handle_key(ctrl_o());

    app.apply_event(started("c2", "read b.txt"));
    app.apply_event(finished("c2", Ok("1\tthird\n2\tfourth")));

    let screen = rendered(&app)?;
    assert!(screen.contains("second"));
    assert!(!screen.contains("fourth"));
    assert!(screen.contains("2 lines"));
    Ok(())
}

fn wheel(kind: MouseEventKind) -> MouseEvent {
    MouseEvent {
        kind,
        column: 0,
        row: 0,
        modifiers: KeyModifiers::NONE,
    }
}

fn draw_chat(app: &mut App, terminal: &mut Terminal<TestBackend>) -> TestResult {
    let mut max_scroll_back = 0;
    terminal.draw(|frame| max_scroll_back = draw(frame, app))?;
    app.limit_scroll(max_scroll_back);
    Ok(())
}

fn app_with_long_history() -> App {
    let mut app = app_waiting_for_answer();
    for number in 0..30 {
        app.apply_event(chunk(&format!("line {number}\n")));
    }
    app
}

#[test]
fn wheel_scrolls_the_chat_by_three_lines_per_notch() -> TestResult {
    let mut terminal = Terminal::new(TestBackend::new(40, 10))?;
    let mut app = app_with_long_history();
    draw_chat(&mut app, &mut terminal)?;

    app.handle_mouse(wheel(MouseEventKind::ScrollUp));
    draw_chat(&mut app, &mut terminal)?;
    assert_eq!(app.scroll_back(), 3);
    app.handle_mouse(wheel(MouseEventKind::ScrollUp));
    draw_chat(&mut app, &mut terminal)?;
    assert_eq!(app.scroll_back(), 6);

    app.handle_mouse(wheel(MouseEventKind::ScrollDown));
    draw_chat(&mut app, &mut terminal)?;
    assert_eq!(app.scroll_back(), 3);
    Ok(())
}

#[test]
fn wheel_scrolls_wherever_the_pointer_is() -> TestResult {
    let mut app = App::default();

    app.handle_mouse(MouseEvent {
        row: 9,
        column: 5,
        ..wheel(MouseEventKind::ScrollUp)
    });

    assert_eq!(app.scroll_back(), 3);
    Ok(())
}

#[test]
fn wheel_down_at_the_bottom_stays_at_the_bottom() -> TestResult {
    let mut app = App::default();

    app.handle_mouse(wheel(MouseEventKind::ScrollDown));

    assert_eq!(app.scroll_back(), 0);
    Ok(())
}

#[test]
fn wheel_scroll_is_limited_to_the_history_length() -> TestResult {
    let mut terminal = Terminal::new(TestBackend::new(40, 10))?;
    let mut app = app_with_long_history();
    draw_chat(&mut app, &mut terminal)?;
    for _ in 0..50 {
        app.handle_mouse(wheel(MouseEventKind::ScrollUp));
    }
    draw_chat(&mut app, &mut terminal)?;
    let limit = app.scroll_back();

    app.handle_mouse(wheel(MouseEventKind::ScrollUp));
    draw_chat(&mut app, &mut terminal)?;

    assert_eq!(app.scroll_back(), limit);
    assert!(limit > 3 && limit < 150);
    Ok(())
}

#[test]
fn other_mouse_events_are_ignored() -> TestResult {
    let mut app = App::default();

    app.handle_mouse(wheel(MouseEventKind::Down(MouseButton::Left)));
    app.handle_mouse(wheel(MouseEventKind::Moved));

    assert_eq!(app.scroll_back(), 0);
    Ok(())
}
