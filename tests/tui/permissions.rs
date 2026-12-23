//! The question before a tool changes something, from the model's call to the file on disk.

use std::{fs, thread, time::Duration};

use fake_responses_api::{Reply, ResponseSteps, Scenario, Step};
use serde_json::json;

use crate::support::Tui;

#[test]
fn an_approved_edit_changes_the_file() {
    let file = TestFile::new("approved.txt", "one\ntwo\n");
    let answer = ResponseSteps::new().text(["All done."]).build();
    let replies = [edit(&file, "two", "2"), answer].map(Reply::stream);
    let tui = Tui::start_with(80, 24, Scenario::new(replies));
    send_and_wait_for_question(&tui);
    assert_eq!(file.text(), "one\ntwo\n");

    wait_until_enter_answers();
    tui.press(&["Enter"]);

    tui.wait_for("All done.");
    assert_eq!(file.text(), "one\n2\n");
}

#[test]
fn clicking_yes_approves_the_edit() {
    let file = TestFile::new("clicked.txt", "one\ntwo\n");
    let answer = ResponseSteps::new().text(["All done."]).build();
    let replies = [edit(&file, "two", "2"), answer].map(Reply::stream);
    let tui = Tui::start_with(80, 24, Scenario::new(replies));
    send_and_wait_for_question(&tui);

    tui.click("Yes (Enter)");

    tui.wait_for("All done.");
    assert_eq!(file.text(), "one\n2\n");
}

#[test]
fn a_refused_edit_leaves_the_file_alone() {
    let file = TestFile::new("refused.txt", "one\ntwo\n");
    let replies = [Reply::stream(edit(&file, "two", "2"))];
    let tui = Tui::start_with(80, 24, Scenario::new(replies));
    send_and_wait_for_question(&tui);

    tui.press(&["Escape"]);

    tui.wait_for("Cancelled");
    assert_eq!(file.text(), "one\ntwo\n");
}

#[test]
fn the_question_disappears_when_the_model_fails() {
    let file = TestFile::new("model_fails.txt", "one\ntwo\n");
    let mut steps = edit(&file, "two", "2");
    // The call is complete, but the response is not: the question shows, then the model fails.
    steps.pop();
    steps.extend([Step::Wait(Duration::from_secs(1)), Step::Disconnect]);
    let tui = Tui::start_with(80, 24, Scenario::new([Reply::stream(steps)]));
    send_and_wait_for_question(&tui);

    tui.wait_until_gone("Yes (Enter)");

    assert!(tui.screen().contains("Type a message"));
    assert_eq!(file.text(), "one\ntwo\n");
}

fn send_and_wait_for_question(tui: &Tui) {
    tui.type_text("Fix it");
    tui.press(&["Enter"]);
    tui.wait_for("Yes (Enter)");
}

/// Enter answers nothing until `QUIET_BEFORE_ENTER` (0.5 s) has passed, and nothing on the screen
/// shows when that is.
#[expect(
    clippy::disallowed_methods,
    reason = "these tests are synchronous, so there is no runtime to block"
)]
fn wait_until_enter_answers() {
    thread::sleep(Duration::from_millis(600));
}

/// A response in which the model only calls `edit`.
fn edit(file: &TestFile, old_text: &str, new_text: &str) -> Vec<Step> {
    let arguments = json!({"path": file.path, "old_text": old_text, "new_text": new_text});
    ResponseSteps::new()
        .tool_call("edit", &arguments.to_string())
        .build()
}

/// Each test has a file of its own, so the tests can run at the same time.
struct TestFile {
    path: String,
}

#[expect(
    clippy::disallowed_methods,
    reason = "these tests are synchronous, so there is no runtime to block"
)]
impl TestFile {
    fn new(name: &str, text: &str) -> Self {
        let path = format!("{}/tui_{name}", env!("CARGO_TARGET_TMPDIR"));
        fs::write(&path, text).expect("the test file was not written");
        Self { path }
    }

    fn text(&self) -> String {
        fs::read_to_string(&self.path).expect("the test file cannot be read")
    }
}
