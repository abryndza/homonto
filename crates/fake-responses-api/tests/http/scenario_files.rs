use std::{fs, path::PathBuf};

use fake_responses_api::Scenario;

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "a plain test with no async runtime, so blocking reads block nothing"
)]
fn every_scenario_file_parses() {
    for path in scenario_files() {
        let text = fs::read_to_string(&path).expect("scenario file is readable");
        let parsed = serde_json::from_str::<Scenario>(&text);
        assert!(
            parsed.is_ok(),
            "{} does not parse: {:?}",
            path.display(),
            parsed.err()
        );
    }
}

/// `demo.sh` depends on the order of the replies: each one ends with the call the demo shows.
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "a plain test with no async runtime, so blocking reads block nothing"
)]
fn demo_scenario_calls_the_tools_in_the_order_of_the_tour() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/scenarios/demo.json");
    let text = fs::read_to_string(path).expect("demo scenario is readable");
    serde_json::from_str::<Scenario>(&text).expect("demo scenario parses");

    let file: serde_json::Value = serde_json::from_str(&text).expect("demo scenario is JSON");
    let tool_calls_per_reply: Vec<Vec<String>> = file
        .get("replies")
        .and_then(serde_json::Value::as_array)
        .expect("replies is a list")
        .iter()
        .map(tool_calls)
        .collect();

    assert_eq!(
        tool_calls_per_reply,
        [
            vec!["read", "glob", "grep"],
            vec!["edit"],
            vec!["bash"],
            vec!["bash"],
            vec![],
        ]
    );
}

/// The names of the tools a reply calls. Checks on the way that the reply ends with
/// `response.completed` and that every call's arguments are JSON.
#[expect(
    clippy::expect_used,
    reason = "a failed setup fails the test; clippy counts only the root package's tests/ as tests"
)]
fn tool_calls(reply: &serde_json::Value) -> Vec<String> {
    let steps = reply
        .pointer("/stream/steps")
        .and_then(serde_json::Value::as_array)
        .expect("a stream reply");
    let events: Vec<serde_json::Value> = steps
        .iter()
        .filter_map(|step| {
            step.pointer("/event/data")
                .and_then(serde_json::Value::as_str)
        })
        .map(|data| serde_json::from_str(data).expect("every event's data is JSON"))
        .collect();
    let last = events.last().expect("a reply has events");
    assert_eq!(last.get("type"), Some(&"response.completed".into()));

    events
        .iter()
        .filter(|event| event.get("type") == Some(&"response.output_item.done".into()))
        .filter(|event| event.pointer("/item/type") == Some(&"function_call".into()))
        .map(|event| {
            let arguments = event
                .pointer("/item/arguments")
                .and_then(serde_json::Value::as_str)
                .expect("arguments");
            serde_json::from_str::<serde_json::Value>(arguments).expect("the arguments are JSON");
            let name = event
                .pointer("/item/name")
                .and_then(serde_json::Value::as_str);
            name.expect("a name").to_owned()
        })
        .collect()
}

/// The JSON files in `scenarios/`. Fails when there are none, so a wrong folder can't
/// make a test pass without checking anything.
#[expect(
    clippy::disallowed_methods,
    reason = "a plain test with no async runtime, so blocking reads block nothing"
)]
#[expect(
    clippy::expect_used,
    reason = "a failed setup fails the test; clippy counts only the root package's tests/ as tests"
)]
fn scenario_files() -> Vec<PathBuf> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/scenarios");
    let files: Vec<PathBuf> = fs::read_dir(dir)
        .expect("scenarios folder is readable")
        .map(|entry| entry.expect("folder entry is readable").path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "json")
        })
        .collect();
    assert!(!files.is_empty(), "no scenario files in {dir}");
    files
}
