//! The model's answer in the history, streamed from fake-azure.

use std::time::Duration;

use fake_azure::{Reply, ResponseSteps, StatusCode, Step};

use crate::support::Tui;

/// Long enough that a test sees the screen between two pieces of an answer.
const PAUSE: Duration = Duration::from_secs(1);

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
