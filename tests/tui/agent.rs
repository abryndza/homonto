//! What the model gets when the user types in the terminal.

use std::{env, time::Duration};

use fake_responses_api::{Reply, Request, ResponseSteps, Scenario, Step};
use serde_json::{Value, json};

use crate::support::Tui;

#[test]
fn sent_message_reaches_the_model() {
    let tui = Tui::start(40, 10);

    send(&tui, "Hello");

    let requests = tui.wait_for_requests(1);
    assert_eq!(
        last_input(&requests),
        json!({"role": "user", "content": "Hello"})
    );
}

#[test]
fn answer_shows_below_the_message() {
    let tui = Tui::start(40, 12);

    send(&tui, "Hello");

    tui.wait_for("› Hello");
    tui.wait_for("Hi.");
}

#[test]
fn error_from_the_model_service_shows_in_the_timeline() {
    let no_replies = Scenario::new([]);
    let tui = Tui::start_with(40, 12, no_replies);

    send(&tui, "Hello");

    tui.wait_for("model service unavailable");
}

#[test]
fn escape_cancels_the_response() {
    let never_ends = Reply::stream(vec![
        Step::response_created("resp_1"),
        Step::Wait(Duration::from_secs(60)),
    ]);
    let answer = Reply::stream(ResponseSteps::new().text(["Hi."]).build());
    let tui = Tui::start_with(40, 10, Scenario::new([never_ends, answer]));
    send(&tui, "first");
    tui.wait_for_requests(1);

    tui.press(&["Escape"]);

    // Without the cancel this message would wait in the queue for the first response to end.
    send(&tui, "second");
    let requests = tui.wait_for_requests(2);
    assert_eq!(
        last_input(&requests),
        json!({"role": "user", "content": "second"})
    );
}

#[test]
fn model_can_read_a_file_before_it_answers() {
    let call = ResponseSteps::new().tool_call("read", r#"{"path":"Cargo.toml"}"#);
    let answer = ResponseSteps::new().text(["It is homonto."]);
    let replies = [call, answer].map(|response| Reply::stream(response.build()));
    let tui = Tui::start_with(40, 12, Scenario::new(replies));

    send(&tui, "What is this?");

    tui.wait_for("It is homonto.");
    let requests = tui.wait_for_requests(2);
    assert!(requests.iter().all(|request| offers_tool(request, "read")));
    let tool_answer = last_input(&requests);
    let file = tool_answer.get("output").and_then(Value::as_str);
    assert!(
        file.is_some_and(|text| text.contains(r#"name = "homonto""#)),
        "{tool_answer}"
    );
}

#[test]
fn system_prompt_says_where_the_agent_runs() {
    let tui = Tui::start(40, 10);

    send(&tui, "Hello");

    let body = last_body(&tui.wait_for_requests(1));
    let system_prompt = body
        .get("instructions")
        .and_then(Value::as_str)
        .expect("no system prompt");
    let directory = env::current_dir().expect("no working directory");
    assert!(system_prompt.contains("coding agent"));
    assert!(system_prompt.contains(&format!("Operating system: {}", env::consts::OS)));
    assert!(system_prompt.contains(&format!("Working directory: {}", directory.display())));
}

fn send(tui: &Tui, message: &str) {
    tui.type_text(message);
    tui.press(&["Enter"]);
}

fn offers_tool(request: &Request, name: &str) -> bool {
    let body = request.json().expect("the request is not JSON");
    let tools = body.get("tools").and_then(Value::as_array);
    tools.is_some_and(|tools| {
        tools
            .iter()
            .any(|tool| tool.get("name") == Some(&json!(name)))
    })
}

/// The newest item of the conversation in the last request.
fn last_input(requests: &[Request]) -> Value {
    let body = last_body(requests);
    let input = body.get("input").and_then(Value::as_array);
    let newest = input.and_then(|input| input.last());
    newest.expect("no input in the request").clone()
}

fn last_body(requests: &[Request]) -> Value {
    let request = requests.last().expect("no requests");
    request.json().expect("the request is not JSON")
}
