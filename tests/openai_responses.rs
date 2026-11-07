//! Integration tests of `OpenAiResponsesProvider::stream` against the fake OpenAI server.

mod common;

use std::sync::Arc;
use std::time::Duration;

use common::fake_openai::{FakeOpenAi, Script, pieces};
use harness::conversation::{Conversation, ResponseItem};
use harness::provider::openai_responses::{OpenAiResponsesConfig, OpenAiResponsesProvider};
use harness::provider::{ModelEvent, Provider, ProviderError, Usage};

const ANSWER: &str = "17 × 23 = 391.\n\n(17×20 = 340; 17×3 = 51; 340 + 51 = 391)";

fn provider_for(server: &FakeOpenAi) -> Arc<dyn Provider> {
    Arc::new(OpenAiResponsesProvider::new(OpenAiResponsesConfig {
        base_url: server.base_url().to_string(),
        api_key: "test-key".to_string(),
        idle_timeout: Duration::from_secs(5),
    }))
}

fn conversation() -> Conversation {
    Conversation {
        system_prompt: "You are a helpful assistant.".to_string(),
        items: vec![ResponseItem::User {
            text: "Ile to 17*23?".to_string(),
        }],
    }
}

async fn collect(
    provider: &dyn Provider,
    conversation: &Conversation,
) -> Vec<Result<ModelEvent, ProviderError>> {
    let mut stream = provider.stream(conversation).await.expect("stream starts");
    let mut events = Vec::new();
    while let Some(event) = stream.recv().await {
        events.push(event);
    }
    events
}

#[tokio::test]
async fn streams_text_chunks_then_assistant_item_then_done() {
    let sse = common::stream_answer_sse();
    let server = FakeOpenAi::start(Script::ok(pieces(&sse, 97, Duration::from_millis(1)))).await;
    let provider = provider_for(&server);

    let events: Vec<ModelEvent> = collect(provider.as_ref(), &conversation())
        .await
        .into_iter()
        .map(|e| e.expect("no error"))
        .collect();

    let (last, rest) = events.split_last().expect("events");
    assert_eq!(
        *last,
        ModelEvent::Done {
            usage: Usage {
                input_tokens: 14,
                output_tokens: 108,
                reasoning_tokens: 64,
            }
        }
    );
    let (item, rest) = rest.split_last().expect("item");
    let (reasoning, chunks) = rest.split_first().expect("reasoning");
    assert_eq!(
        *reasoning,
        ModelEvent::ItemCompleted(ResponseItem::Reasoning {
            id: Some("rs_a01".to_string()),
            encrypted: "ENCRYPTED_REASONING_PLACEHOLDER_a02".to_string(),
        })
    );
    assert_eq!(
        *item,
        ModelEvent::ItemCompleted(ResponseItem::Assistant {
            id: Some("msg_a01".to_string()),
            text: ANSWER.to_string(),
        })
    );
    let text: String = chunks
        .iter()
        .map(|e| match e {
            ModelEvent::TextChunk(t) => t.as_str(),
            other => panic!("expected TextChunk, got {other:?}"),
        })
        .collect();
    assert_eq!(chunks.len(), 24);
    assert_eq!(text, ANSWER);
}

#[tokio::test]
async fn sends_expected_request() {
    let sse = common::stream_answer_sse();
    let server = FakeOpenAi::start(Script::ok(pieces(&sse, 4096, Duration::ZERO))).await;
    let provider = provider_for(&server);

    collect(provider.as_ref(), &conversation()).await;

    let requests = server.requests();
    assert_eq!(requests.len(), 1);
    let request = &requests[0];
    assert_eq!(request.method, "POST");
    assert_eq!(request.path, "/responses");
    assert_eq!(request.header("api-key"), Some("test-key"));

    let body = &request.body;
    assert_eq!(body["model"], "gpt-5-mini");
    assert_eq!(body["stream"], true);
    assert_eq!(body["store"], false);
    assert_eq!(
        body["include"],
        serde_json::json!(["reasoning.encrypted_content"])
    );
    assert_eq!(body["reasoning"]["effort"], "low");
    assert!(body["reasoning"].get("summary").is_none());

    let input = body["input"].as_array().expect("input array");
    assert_eq!(input.len(), 2);
    assert_eq!(input[0]["role"], "developer");
    assert_eq!(
        input[0]["content"][0]["text"],
        "You are a helpful assistant."
    );
    assert_eq!(input[1]["role"], "user");
    assert_eq!(input[1]["content"][0]["text"], "Ile to 17*23?");
}

#[tokio::test]
async fn empty_system_prompt_sends_no_developer_message() {
    let sse = common::stream_answer_sse();
    let server = FakeOpenAi::start(Script::ok(pieces(&sse, 4096, Duration::ZERO))).await;
    let provider = provider_for(&server);
    let conversation = Conversation {
        system_prompt: String::new(),
        ..conversation()
    };

    collect(provider.as_ref(), &conversation).await;

    let requests = server.requests();
    assert_eq!(
        requests[0].body["input"],
        serde_json::json!([
            {"role": "user", "content": [{"type": "input_text", "text": "Ile to 17*23?"}]},
        ])
    );
}

#[tokio::test]
async fn sends_full_history_with_reasoning_and_ids() {
    let sse = common::stream_answer_sse();
    let server = FakeOpenAi::start(Script::ok(pieces(&sse, 4096, Duration::ZERO))).await;
    let provider = provider_for(&server);
    let conversation = Conversation {
        system_prompt: "sys".to_string(),
        items: vec![
            ResponseItem::User {
                text: "q1".to_string(),
            },
            ResponseItem::Reasoning {
                id: Some("rs_1".to_string()),
                encrypted: "ENC1".to_string(),
            },
            ResponseItem::Assistant {
                id: Some("msg_1".to_string()),
                text: "a1".to_string(),
            },
            ResponseItem::Reasoning {
                id: None,
                encrypted: "ENC2".to_string(),
            },
            ResponseItem::Assistant {
                id: None,
                text: "a2".to_string(),
            },
            ResponseItem::User {
                text: "q2".to_string(),
            },
        ],
    };

    collect(provider.as_ref(), &conversation).await;

    let requests = server.requests();
    let input = &requests[0].body["input"];
    assert_eq!(
        *input,
        serde_json::json!([
            {"role": "developer", "content": [{"type": "input_text", "text": "sys"}]},
            {"role": "user", "content": [{"type": "input_text", "text": "q1"}]},
            {"type": "reasoning", "id": "rs_1", "summary": [], "encrypted_content": "ENC1"},
            {"id": "msg_1", "role": "assistant", "content": [{"type": "output_text", "text": "a1"}]},
            {"type": "reasoning", "summary": [], "encrypted_content": "ENC2"},
            {"role": "assistant", "content": [{"type": "output_text", "text": "a2"}]},
            {"role": "user", "content": [{"type": "input_text", "text": "q2"}]},
        ])
    );
}

fn sse_for(items: &[serde_json::Value]) -> Vec<u8> {
    let mut out = String::new();
    for item in items {
        let event = serde_json::json!({"type": "response.output_item.done", "item": item});
        out.push_str(&format!("data: {event}\n\n"));
    }
    let completed = serde_json::json!({
        "type": "response.completed",
        "response": {"usage": {
            "input_tokens": 1, "output_tokens": 2,
            "output_tokens_details": {"reasoning_tokens": 0}
        }}
    });
    out.push_str(&format!("data: {completed}\n\n"));
    out.into_bytes()
}

async fn items_from(items: &[serde_json::Value]) -> Vec<ResponseItem> {
    let sse = sse_for(items);
    let server = FakeOpenAi::start(Script::ok(pieces(&sse, 4096, Duration::ZERO))).await;
    let provider = provider_for(&server);
    collect(provider.as_ref(), &conversation())
        .await
        .into_iter()
        .filter_map(|e| match e.expect("no error") {
            ModelEvent::ItemCompleted(item) => Some(item),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn concatenates_output_text_parts_and_ignores_refusal() {
    let items = items_from(&[serde_json::json!({
        "type": "message", "id": "msg_x", "role": "assistant",
        "content": [
            {"type": "output_text", "text": "Hello, "},
            {"type": "refusal", "refusal": "nope"},
            {"type": "output_text", "text": "world"}
        ]
    })])
    .await;
    assert_eq!(
        items,
        vec![ResponseItem::Assistant {
            id: Some("msg_x".to_string()),
            text: "Hello, world".to_string()
        }]
    );
}

#[tokio::test]
async fn message_with_only_refusal_gives_no_item() {
    let items = items_from(&[serde_json::json!({
        "type": "message", "id": "msg_x", "role": "assistant",
        "content": [{"type": "refusal", "refusal": "nope"}]
    })])
    .await;
    assert!(items.is_empty());
}

#[tokio::test]
async fn non_assistant_message_is_ignored() {
    let items = items_from(&[serde_json::json!({
        "type": "message", "id": "msg_x", "role": "user",
        "content": [{"type": "output_text", "text": "hi"}]
    })])
    .await;
    assert!(items.is_empty());
}
