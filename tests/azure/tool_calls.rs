//! What every provider has to get right about tool calls: `arguments` is the JSON object the model
//! meant, whatever form its API uses. A new provider needs the same four tests.

use fake_responses_api::{FakeResponsesApi, Reply, ResponseSteps, StatusCode};
use homonto::provider::{ConversationItem, ModelEvent};
use homonto::tool::{ToolError, tools_factory};
use serde_json::{Value, json};

use crate::support::{answer, provider, start};

#[tokio::test]
async fn a_call_of_a_real_tool_can_be_run() {
    let arguments = received(r#"{"path":"src/main.rs"}"#).await;

    let execution = tools_factory::create("read", &arguments).unwrap();

    assert_eq!(execution.describe(), "read src/main.rs");
}

#[tokio::test]
async fn every_kind_of_value_keeps_its_type() {
    let arguments = received(
        r#"{"text":"a \"b\"\nż <x>","count":5,"ratio":0.5,"all":true,"limit":null,
            "list":["a","b"],"nested":{"edits":[{"old":"1","new":"2"}]}}"#,
    )
    .await;

    assert_eq!(
        arguments,
        json!({
            "text": "a \"b\"\nż <x>",
            "count": 5,
            "ratio": 0.5,
            "all": true,
            "limit": null,
            "list": ["a", "b"],
            "nested": {"edits": [{"old": "1", "new": "2"}]},
        })
    );
}

#[tokio::test]
async fn broken_arguments_are_a_tool_error_and_not_a_failed_response() {
    let arguments = received(r#"{"path":"src/ma"#).await;

    let error = tools_factory::create("read", &arguments).err();

    assert!(
        matches!(error, Some(ToolError::InvalidArguments(_))),
        "{error:?}"
    );
}

#[tokio::test]
async fn the_next_request_sends_the_same_arguments_back() {
    for arguments in [r#"{"path":"src/main.rs"}"#, r#"{"path":"src/ma"#] {
        let server = start([call(arguments), done()]);
        let mut provider = provider(&server);

        answer(&mut provider, "Hi").await;
        answer(&mut provider, "Go on").await;

        let request = server.requests().remove(1).json().unwrap();
        assert_eq!(
            request.pointer("/input/1/arguments"),
            Some(&json!(arguments))
        );
    }
}

/// The arguments the provider gives when the model calls `read` with `arguments`.
async fn received(arguments: &str) -> Value {
    let server: FakeResponsesApi = start([call(arguments)]);
    let (events, error) = answer(&mut provider(&server), "Hi").await;
    assert!(error.is_none(), "{error:?}");

    events
        .into_iter()
        .find_map(|event| {
            let ModelEvent::ItemCompleted(ConversationItem::ToolCall { arguments, .. }) = event
            else {
                return None;
            };
            Some(arguments)
        })
        .expect("no tool call arrived")
}

fn call(arguments: &str) -> Reply {
    stream(ResponseSteps::new().tool_call("read", arguments))
}

fn done() -> Reply {
    stream(ResponseSteps::new().text(["Done"]))
}

fn stream(response: ResponseSteps) -> Reply {
    Reply::Stream {
        status: StatusCode::OK,
        steps: response.build(),
        chunking: None,
    }
}
