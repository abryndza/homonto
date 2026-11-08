// Each test crate uses a different part of the fake server.
#[allow(dead_code)]
mod fake_openai_server;

use std::{error::Error, sync::Arc, time::Duration};

use fake_openai_server::{FakeOpenAiServer, Script, Step, in_pieces};
use serde_json::json;

use harness::{
    conversation::{Conversation, ResponseItem},
    provider::{
        ModelEvent, ModelEventStream, Provider, Usage,
        openai_responses::{OpenAiResponsesConfig, OpenAiResponsesProvider},
    },
};

type TestResult = Result<(), Box<dyn Error>>;

const STREAMED_ANSWER: &[u8] = include_bytes!("fixtures/streamed_answer.sse");

#[tokio::test]
async fn streamed_answer_yields_reasoning_then_text_chunks_then_assistant_message_then_usage()
-> TestResult {
    let server = FakeOpenAiServer::start(answer_with(in_pieces(
        STREAMED_ANSWER,
        700,
        Duration::from_millis(1),
    )))
    .await?;

    let events = collect(provider(&server).stream(&question()).await?).await?;

    let text = "17 × 23 = 391.\n\n(17×20 = 340; 17×3 = 51; 340 + 51 = 391)";
    let [reasoning, chunks @ .., item, done] = events.as_slice() else {
        panic!("expected reasoning, chunks, an item and done, got {events:?}");
    };
    assert_eq!(
        reasoning,
        &ModelEvent::ItemCompleted(ResponseItem::Reasoning {
            id: Some("rs_a01".to_owned()),
            encrypted: "ENCRYPTED_REASONING_PLACEHOLDER_a02".to_owned(),
        })
    );
    assert_eq!(chunks.len(), 24);
    assert_eq!(joined_text(chunks), Some(text.to_owned()));
    assert_eq!(
        item,
        &ModelEvent::ItemCompleted(ResponseItem::Assistant {
            id: Some("msg_a01".to_owned()),
            text: text.to_owned(),
        })
    );
    assert_eq!(
        done,
        &ModelEvent::Done {
            usage: Usage {
                input_tokens: 14,
                output_tokens: 108,
                reasoning_tokens: 64,
            }
        }
    );
    Ok(())
}

#[tokio::test]
async fn request_streams_without_storing_and_sends_system_prompt_as_first_developer_message()
-> TestResult {
    let server = FakeOpenAiServer::start(answer_with(Vec::new())).await?;

    provider(&server).stream(&question()).await?;

    let request = server.single_request();
    assert_eq!(request.header("api-key"), Some("test-key"));
    assert_eq!(request.body["model"], json!("gpt-5-mini"));
    assert_eq!(request.body["stream"], json!(true));
    assert_eq!(request.body["store"], json!(false));
    assert_eq!(
        request.body["include"],
        json!(["reasoning.encrypted_content"])
    );
    assert_eq!(request.body["reasoning"], json!({ "effort": "low" }));
    assert_eq!(
        request.body["input"],
        json!([
            {
                "type": "message",
                "role": "developer",
                "content": [{ "type": "input_text", "text": "You are a helpful assistant." }],
            },
            {
                "type": "message",
                "role": "user",
                "content": [{ "type": "input_text", "text": "Ile to 17*23?" }],
            },
        ])
    );
    Ok(())
}

#[tokio::test]
async fn request_sends_history_in_order_with_ids_when_present_and_empty_reasoning_summary()
-> TestResult {
    let server = FakeOpenAiServer::start(answer_with(Vec::new())).await?;
    let conversation = Conversation {
        system_prompt: "You are a helpful assistant.".to_owned(),
        items: vec![
            ResponseItem::User {
                text: "Ile to 17*23?".to_owned(),
            },
            ResponseItem::Reasoning {
                id: Some("rs_a01".to_owned()),
                encrypted: "ENCRYPTED_a".to_owned(),
            },
            ResponseItem::Assistant {
                id: Some("msg_a01".to_owned()),
                text: "391".to_owned(),
            },
            ResponseItem::Reasoning {
                id: None,
                encrypted: "ENCRYPTED_b".to_owned(),
            },
            ResponseItem::Assistant {
                id: None,
                text: "Still 391".to_owned(),
            },
            ResponseItem::User {
                text: "A 17*24?".to_owned(),
            },
        ],
    };

    provider(&server).stream(&conversation).await?;

    assert_eq!(
        server.single_request().body["input"],
        json!([
            {
                "type": "message",
                "role": "developer",
                "content": [{ "type": "input_text", "text": "You are a helpful assistant." }],
            },
            {
                "type": "message",
                "role": "user",
                "content": [{ "type": "input_text", "text": "Ile to 17*23?" }],
            },
            {
                "type": "reasoning",
                "id": "rs_a01",
                "summary": [],
                "encrypted_content": "ENCRYPTED_a",
            },
            {
                "type": "message",
                "id": "msg_a01",
                "role": "assistant",
                "content": [{ "type": "output_text", "text": "391" }],
            },
            {
                "type": "reasoning",
                "summary": [],
                "encrypted_content": "ENCRYPTED_b",
            },
            {
                "type": "message",
                "role": "assistant",
                "content": [{ "type": "output_text", "text": "Still 391" }],
            },
            {
                "type": "message",
                "role": "user",
                "content": [{ "type": "input_text", "text": "A 17*24?" }],
            },
        ])
    );
    Ok(())
}

#[tokio::test]
async fn assistant_message_text_is_its_output_text_parts_concatenated() -> TestResult {
    let server = FakeOpenAiServer::start(answer_with(sse(&[
        message_done(
            "assistant",
            json!([
                { "type": "output_text", "text": "17 × 23 " },
                { "type": "refusal", "refusal": "ignored" },
                { "type": "output_text", "text": "= 391." },
            ]),
        ),
        completed(),
    ])))
    .await?;

    let events = collect(provider(&server).stream(&question()).await?).await?;

    assert_eq!(
        events,
        [
            ModelEvent::ItemCompleted(ResponseItem::Assistant {
                id: Some("msg_b01".to_owned()),
                text: "17 × 23 = 391.".to_owned(),
            }),
            completed_usage(),
        ]
    );
    Ok(())
}

#[tokio::test]
async fn message_with_only_a_refusal_yields_no_item() -> TestResult {
    let server = FakeOpenAiServer::start(answer_with(sse(&[
        message_done(
            "assistant",
            json!([{ "type": "refusal", "refusal": "I can't help with that." }]),
        ),
        completed(),
    ])))
    .await?;

    let events = collect(provider(&server).stream(&question()).await?).await?;

    assert_eq!(events, [completed_usage()]);
    Ok(())
}

#[tokio::test]
async fn message_with_a_role_other_than_assistant_yields_no_item() -> TestResult {
    let server = FakeOpenAiServer::start(answer_with(sse(&[
        message_done(
            "user",
            json!([{ "type": "output_text", "text": "Not from the model." }]),
        ),
        completed(),
    ])))
    .await?;

    let events = collect(provider(&server).stream(&question()).await?).await?;

    assert_eq!(events, [completed_usage()]);
    Ok(())
}

/// An SSE body with one `data:` event per JSON value, sent in one piece.
fn sse(events: &[serde_json::Value]) -> Vec<Step> {
    let body: String = events
        .iter()
        .map(|event| format!("data: {event}\n\n"))
        .collect();
    vec![Step::Send(body.into_bytes())]
}

fn message_done(role: &str, content: serde_json::Value) -> serde_json::Value {
    json!({
        "type": "response.output_item.done",
        "item": { "id": "msg_b01", "type": "message", "role": role, "content": content },
    })
}

fn completed() -> serde_json::Value {
    json!({
        "type": "response.completed",
        "response": {
            "usage": {
                "input_tokens": 10,
                "output_tokens": 5,
                "output_tokens_details": { "reasoning_tokens": 2 },
            },
        },
    })
}

/// The `Done` event for [`completed`].
fn completed_usage() -> ModelEvent {
    ModelEvent::Done {
        usage: Usage {
            input_tokens: 10,
            output_tokens: 5,
            reasoning_tokens: 2,
        },
    }
}

fn answer_with(steps: Vec<Step>) -> Script {
    Script { status: 200, steps }
}

fn provider(server: &FakeOpenAiServer) -> Arc<dyn Provider> {
    Arc::new(OpenAiResponsesProvider::new(OpenAiResponsesConfig {
        base_url: server.base_url().to_owned(),
        api_key: "test-key".to_owned(),
        idle_timeout: Duration::from_millis(200),
    }))
}

fn question() -> Conversation {
    Conversation {
        system_prompt: "You are a helpful assistant.".to_owned(),
        items: vec![ResponseItem::User {
            text: "Ile to 17*23?".to_owned(),
        }],
    }
}

async fn collect(mut stream: ModelEventStream) -> Result<Vec<ModelEvent>, Box<dyn Error>> {
    let mut events = Vec::new();
    while let Some(event) = stream.recv().await {
        events.push(event?);
    }
    Ok(events)
}

/// The concatenated text, or `None` if any event is not a text chunk.
fn joined_text(events: &[ModelEvent]) -> Option<String> {
    events
        .iter()
        .map(|event| match event {
            ModelEvent::TextChunk(text) => Some(text.as_str()),
            ModelEvent::ItemCompleted(_) | ModelEvent::Done { .. } => None,
        })
        .collect()
}
