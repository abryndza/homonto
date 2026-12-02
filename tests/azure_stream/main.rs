//! `AzureProvider` against fake-azure: what the server answers goes in, the events of the
//! stream come out.

#[path = "../azure_support/mod.rs"]
mod support;

use fake_azure::{FakeAzure, Reply, ResponseSteps, StatusCode, Step};
use futures_util::StreamExt;
use homonto::provider::{
    ConversationItem, Effort, Input, ModelEvent, Provider, ProviderError, Usage,
};
use serde_json::{Value, json};
use support::{MODEL, answer, provider, start};

#[tokio::test]
async fn a_streamed_answer_ends_with_its_items_and_usage() {
    let server = start([stream(
        ResponseSteps::new()
            .text(["Hel", "lo"])
            .tool_call("read", r#"{"path":"src/main.rs"}"#)
            .build(),
    )]);
    let mut provider = provider(&server);

    let (events, error) = answer(&mut provider, "Hi").await;

    assert_eq!(
        events,
        [
            ModelEvent::TextChunk("Hel".to_owned()),
            ModelEvent::TextChunk("lo".to_owned()),
            ModelEvent::ItemCompleted(ConversationItem::Assistant {
                text: "Hello".to_owned()
            }),
            ModelEvent::ItemCompleted(ConversationItem::ToolCall {
                call_id: "call_1".to_owned(),
                name: "read".to_owned(),
                arguments: r#"{"path":"src/main.rs"}"#.to_owned(),
            }),
            ModelEvent::Completed { usage: usage() },
        ]
    );
    assert!(error.is_none(), "{error:?}");
}

#[tokio::test]
async fn the_next_request_carries_the_items_of_the_last_response() {
    let server = start([
        stream(ResponseSteps::new().reasoning([]).text(["Hello"]).build()),
        stream(ResponseSteps::new().text(["Fine"]).build()),
    ]);
    let mut provider = provider(&server);

    answer(&mut provider, "Hi").await;
    answer(&mut provider, "How are you?").await;

    assert_eq!(
        sent_input(&server, 1),
        json!([
            {"role": "user", "content": "Hi"},
            {"type": "reasoning", "summary": [], "encrypted_content": "encrypted_rs_1"},
            {"role": "assistant", "content": "Hello"},
            {"role": "user", "content": "How are you?"},
        ])
    );
}

#[tokio::test]
async fn a_body_cut_before_completed_is_stream_closed_and_keeps_completed_items() {
    let mut cut = ResponseSteps::new().text(["Hello"]).text(["Wor"]).build();
    // Drops `response.completed`, then the end of the second message.
    cut.truncate(cut.len() - 4);
    let server = start([stream(cut), stream(ResponseSteps::new().build())]);
    let mut provider = provider(&server);

    let (_, error) = answer(&mut provider, "Hi").await;
    answer(&mut provider, "Go on").await;

    assert!(
        matches!(error, Some(ProviderError::StreamClosed)),
        "{error:?}"
    );
    assert_eq!(
        sent_input(&server, 1),
        json!([
            {"role": "user", "content": "Hi"},
            {"role": "assistant", "content": "Hello"},
            {"role": "user", "content": "Go on"},
        ])
    );
}

#[tokio::test]
async fn a_broken_connection_is_a_network_error() {
    let mut steps = ResponseSteps::new().text(["Hello"]).build();
    steps.insert(steps.len() - 1, Step::Disconnect);
    let server = start([stream(steps)]);
    let mut provider = provider(&server);

    let (events, error) = answer(&mut provider, "Hi").await;

    assert!(
        matches!(error, Some(ProviderError::Network { .. })),
        "{error:?}"
    );
    assert_eq!(
        events.last(),
        Some(&ModelEvent::ItemCompleted(ConversationItem::Assistant {
            text: "Hello".to_owned()
        }))
    );
}

#[tokio::test]
async fn a_stream_dropped_halfway_keeps_the_items_completed_so_far() {
    let server = start([
        stream(ResponseSteps::new().text(["Hello"]).text(["World"]).build()),
        stream(ResponseSteps::new().build()),
    ]);
    let mut provider = provider(&server);

    provider.push(Input::UserMessage("Hi".to_owned()));
    let mut events = provider.stream(MODEL, Effort::Low).await.unwrap();
    while let Some(event) = events.next().await {
        if matches!(event, Ok(ModelEvent::ItemCompleted(_))) {
            break;
        }
    }
    drop(events);
    answer(&mut provider, "Go on").await;

    assert_eq!(
        sent_input(&server, 1),
        json!([
            {"role": "user", "content": "Hi"},
            {"role": "assistant", "content": "Hello"},
            {"role": "user", "content": "Go on"},
        ])
    );
}

fn stream(steps: Vec<Step>) -> Reply {
    Reply::Stream {
        status: StatusCode::OK,
        steps,
        chunking: None,
    }
}

/// The `input` of the request the server got as the `index`th, from 0.
fn sent_input(server: &FakeAzure, index: usize) -> Value {
    let request = server.requests().into_iter().nth(index).unwrap();
    request
        .json()
        .unwrap()
        .pointer_mut("/input")
        .map(Value::take)
        .unwrap()
}

/// `fake_azure::USAGE` as the provider reports it.
fn usage() -> Usage {
    Usage {
        input_tokens: fake_azure::USAGE.input_tokens,
        cached_input_tokens: fake_azure::USAGE.cached_input_tokens,
        output_tokens: fake_azure::USAGE.output_tokens,
        reasoning_tokens: fake_azure::USAGE.reasoning_tokens,
    }
}
