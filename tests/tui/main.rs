use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use harness::{
    agent::{Command, Event},
    provider::{ProviderError, Usage},
    tui::{App, Status, ViewMessage},
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn type_text(app: &mut App, text: &str) {
    for character in text.chars() {
        app.handle_key(key(KeyCode::Char(character)));
    }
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

    assert_eq!(command, Some(Command::UserMessage("Hi".to_owned())));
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

    assert_eq!(command, Some(Command::UserMessage("More".to_owned())));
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

    assert_eq!(command, None);
    assert_eq!(app.input(), "Wait");
    assert_eq!(app.messages(), [user("Hi")]);
    Ok(())
}

#[test]
fn enter_with_empty_input_sends_nothing() -> TestResult {
    let mut app = App::default();

    let command = app.handle_key(key(KeyCode::Enter));

    assert_eq!(command, None);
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

    app.apply_event(Event::TurnFailed(ProviderError::RateLimited(
        "slow down".to_owned(),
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
fn ctrl_c_while_streaming_sends_cancel_and_leaves_the_view_unchanged() -> TestResult {
    let mut app = app_waiting_for_answer();
    app.apply_event(chunk("Hel"));

    let command = app.handle_key(ctrl_c());

    assert_eq!(command, Some(Command::Cancel));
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

    app.apply_event(Event::TurnFailed(ProviderError::Timeout));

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
    app.apply_event(Event::TurnFailed(ProviderError::Timeout));
    type_text(&mut app, "Retry");

    let command = app.handle_key(key(KeyCode::Enter));

    assert_eq!(command, Some(Command::UserMessage("Retry".to_owned())));
    Ok(())
}

#[test]
fn ctrl_c_when_idle_sends_nothing() -> TestResult {
    let mut app = App::default();

    let command = app.handle_key(ctrl_c());

    assert_eq!(command, None);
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
