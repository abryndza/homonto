//! The model's answer in the history, streamed from fake-azure.

use std::time::Duration;

use fake_azure::{Reply, ResponseSteps, StatusCode, Step};

use crate::support::Tui;

/// Long enough that a test sees the screen between two pieces of an answer.
const PAUSE: Duration = Duration::from_secs(1);

/// Longer than any test waits, so the response is still streaming when the test acts.
const STALL: Duration = Duration::from_secs(60);

#[test]
fn the_answer_streams_in_below_the_message() {
    let mut steps = ResponseSteps::new()
        .text(["First piece.", " Second piece."])
        .build();
    pause_before(&mut steps, &Step::text_delta("msg_1", " Second piece."));
    let tui = Tui::answering([stream(steps)], 60, 12);

    send(&tui, "Hello");

    tui.wait_for("First piece.");
    assert!(!tui.screen().contains("Second piece."));
    tui.wait_for("First piece. Second piece.");
    assert_in_order(&tui.screen(), &["› Hello", "First piece. Second piece."]);
}

#[test]
fn each_answer_follows_its_message() {
    let tui = Tui::answering(
        [
            stream(ResponseSteps::new().text(["First answer."]).build()),
            stream(ResponseSteps::new().text(["Second answer."]).build()),
        ],
        60,
        16,
    );
    send(&tui, "Hello");
    tui.wait_for("First answer.");

    send(&tui, "Again");

    tui.wait_for("Second answer.");
    assert_in_order(
        &tui.screen(),
        &["› Hello", "First answer.", "› Again", "Second answer."],
    );
}

#[test]
fn the_reasoning_title_shows_until_the_answer_streams() {
    let mut steps = ResponseSteps::new()
        .reasoning(["**Calculating 17 × 23**", "\n\nThe user asked."])
        .text(["391"])
        .build();
    pause_before(&mut steps, &Step::text_delta("msg_1", "391"));
    let tui = Tui::answering([stream(steps)], 60, 12);

    send(&tui, "Hello");

    tui.wait_for("• Calculating 17 × 23");
    tui.wait_for("391");
    let screen = tui.screen();
    assert!(!screen.contains("Calculating"), "{screen}");
}

#[test]
fn a_broken_stream_replaces_the_unfinished_answer_with_the_error() {
    let steps = vec![
        Step::response_created("resp_1"),
        Step::message_added("msg_1"),
        Step::content_part_added("msg_1"),
        Step::text_delta("msg_1", "Unfinished answer"),
        Step::Wait(PAUSE),
        Step::Disconnect,
    ];
    let tui = Tui::answering([stream(steps)], 60, 12);
    send(&tui, "Hello");
    tui.wait_for("Unfinished answer");

    tui.wait_for("network error");

    let screen = tui.screen();
    assert!(!screen.contains("Unfinished answer"), "{screen}");
    assert_in_order(&screen, &["› Hello", "network error"]);
}

#[test]
fn escape_replaces_the_unfinished_answer_with_interrupted() {
    let steps = vec![
        Step::response_created("resp_1"),
        Step::message_added("msg_1"),
        Step::content_part_added("msg_1"),
        Step::text_delta("msg_1", "Unfinished answer"),
        Step::Wait(STALL),
    ];
    let tui = Tui::answering([stream(steps)], 60, 12);
    send(&tui, "Hello");
    tui.wait_for("Unfinished answer");

    tui.press(&["Escape"]);

    tui.wait_for("⏹ Interrupted");
    let screen = tui.screen();
    assert!(!screen.contains("Unfinished answer"), "{screen}");
    assert_in_order(&screen, &["› Hello", "⏹ Interrupted"]);
}

fn send(tui: &Tui, message: &str) {
    tui.type_text(message);
    tui.wait_for(message);
    tui.press(&["Enter"]);
}

fn stream(steps: Vec<Step>) -> Reply {
    Reply::Stream {
        status: StatusCode::OK,
        steps,
        chunking: None,
    }
}

/// Holds the stream back for `PAUSE` before `step`.
fn pause_before(steps: &mut Vec<Step>, step: &Step) {
    let index = steps
        .iter()
        .position(|candidate| candidate == step)
        .expect("the step is not in the response");
    steps.insert(index, Step::Wait(PAUSE));
}

fn assert_in_order(screen: &str, texts: &[&str]) {
    let positions: Vec<Option<usize>> = texts.iter().map(|text| screen.find(text)).collect();
    assert!(
        positions.iter().all(Option::is_some) && positions.is_sorted(),
        "expected {texts:?} in this order:\n{screen}"
    );
}
