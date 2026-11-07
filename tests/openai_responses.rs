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
    let (item, chunks) = rest.split_last().expect("item");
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
