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
async fn streamed_answer_yields_text_chunks_then_assistant_message_then_usage() -> TestResult {
    let server = FakeOpenAiServer::start(answer_with(in_pieces(
        STREAMED_ANSWER,
        700,
        Duration::from_millis(1),
    )))
    .await?;

    let events = collect(provider(&server).stream(&question()).await?).await?;

    let text = "17 × 23 = 391.\n\n(17×20 = 340; 17×3 = 51; 340 + 51 = 391)";
    let [chunks @ .., item, done] = events.as_slice() else {
        panic!("expected chunks, an item and done, got {events:?}");
    };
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
