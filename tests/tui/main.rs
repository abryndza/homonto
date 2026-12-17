mod agent;
mod permissions;
mod start;
mod support;

use support::Tui;

#[test]
fn starts_with_empty_timeline_and_a_hint() {
    let tui = Tui::start(40, 10);

    tui.wait_for("No messages yet");
}

#[test]
fn typed_text_shows_in_the_chat_input() {
    let tui = Tui::start(40, 10);

    tui.type_text("Hello");

    tui.wait_for("Hello");
}

#[test]
fn enter_sends_the_message_to_timeline() {
    let tui = Tui::start(40, 10);
    tui.type_text("Hello");

    tui.press(&["Enter"]);

    tui.wait_for("› Hello");
    assert!(tui.screen().contains("Type a message"));
}

#[test]
fn shift_enter_breaks_the_line() {
    let tui = Tui::start(40, 10);

    send_two_lines(&tui, "Shift+Enter");

    tui.wait_for("› Hello");
    assert_line_after(&tui.screen(), "› Hello", "   world");
}

#[test]
fn ctrl_j_breaks_the_line() {
    let tui = Tui::start(40, 10);

    send_two_lines(&tui, "Ctrl+J");

    tui.wait_for("› Hello");
    assert_line_after(&tui.screen(), "› Hello", "   world");
}

#[test]
fn pasted_lines_stay_in_the_chat_input() {
    let tui = Tui::start(40, 12);

    tui.paste("first\nsecond");

    tui.wait_for("second");
    let screen = tui.screen();
    assert_line_after(&screen, "first", " second");
    assert!(screen.contains("No messages yet"));
}

#[test]
fn chat_input_grows_to_show_every_line() {
    let tui = Tui::start(40, 12);

    tui.type_text("one");
    tui.press(&["Ctrl+J"]);
    tui.type_text("two");
    tui.press(&["Ctrl+J"]);
    tui.type_text("three");

    tui.wait_for("three");
    let screen = tui.screen();
    assert_line_after(&screen, "one", " two");
    assert_line_after(&screen, "two", " three");
}

#[test]
fn ctrl_c_quits_when_nothing_is_selected() {
    let tui = Tui::start(40, 10);

    tui.press(&["Ctrl+C"]);

    tui.wait_for_exit();
}

#[test]
fn ctrl_c_copies_the_selection_and_keeps_running() {
    let tui = Tui::start(40, 10);
    tui.type_text("Hello");
    tui.press(&["Shift+Left", "Shift+Left"]);

    tui.press(&["Ctrl+C"]);

    assert_eq!(tui.clipboard(), "lo");
    tui.type_text(" again");
    tui.wait_for("again");
}

#[test]
fn chat_input_stays_at_the_bottom_after_resize() {
    let tui = Tui::start(40, 10);

    tui.resize(60, 16);

    // Row 15 is the status line.
    assert_eq!(row_of(&tui.screen(), "Type a message"), Some(13));
}

/// Types "Hello", breaks the line with `newline`, types "world" and sends both lines.
fn send_two_lines(tui: &Tui, newline: &str) {
    tui.type_text("Hello");
    tui.press(&[newline]);
    tui.type_text("world");
    tui.wait_for("world");
    tui.press(&["Enter"]);
}

fn row_of(screen: &str, text: &str) -> Option<usize> {
    screen.lines().position(|line| line.contains(text))
}

fn assert_line_after(screen: &str, first: &str, second: &str) {
    let row = row_of(screen, first).expect("first line is not on screen");
    let next = screen.lines().nth(row + 1).unwrap_or_default();
    assert!(
        next.starts_with(second),
        "expected {second:?} below {first:?}:\n{screen}"
    );
}
