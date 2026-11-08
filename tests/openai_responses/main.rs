mod errors;
mod support;

use std::{error::Error, time::Duration};

use serde_json::json;

use harness::{
    conversation::{Conversation, ResponseItem},
    provider::{ModelEvent, Usage},
};
use support::{
    STREAMED_ANSWER, TestResult, answer_with, answer_with_events, completed_response,
    fake_openai_server::{FakeOpenAiServer, in_pieces},
    message_done, provider, question,
};

#[tokio::test]
async fn streamed_answer_yields_reasoning_then_text_chunks_then_assistant_message_then_usage()
-> TestResult {
    let server = FakeOpenAiServer::start(answer_with(in_pieces(
        STREAMED_ANSWER,
        700,
        Duration::from_millis(1),
    )))
    .await?;

    let events = stream_events(&server).await?;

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
async fn request_sends_the_api_key_header() -> TestResult {
    let server = FakeOpenAiServer::start(answer_with(Vec::new())).await?;

    provider(server.base_url()).stream(&question()).await?;

    assert_eq!(server.single_request().header("api-key"), Some("test-key"));
    Ok(())
}

#[tokio::test]
async fn request_asks_gpt_5_mini_for_low_reasoning_effort() -> TestResult {
    let server = FakeOpenAiServer::start(answer_with(Vec::new())).await?;

    provider(server.base_url()).stream(&question()).await?;

    let body = server.single_request().body;
    assert_eq!(body["model"], json!("gpt-5-mini"));
    assert_eq!(body["reasoning"], json!({ "effort": "low" }));
    Ok(())
}

#[tokio::test]
async fn request_streams_without_storing_and_includes_encrypted_reasoning() -> TestResult {
    let server = FakeOpenAiServer::start(answer_with(Vec::new())).await?;

    provider(server.base_url()).stream(&question()).await?;

    let body = server.single_request().body;
    assert_eq!(body["stream"], json!(true));
    assert_eq!(body["store"], json!(false));
    assert_eq!(body["include"], json!(["reasoning.encrypted_content"]));
    Ok(())
}

#[tokio::test]
async fn request_sends_system_prompt_as_first_developer_message() -> TestResult {
    let server = FakeOpenAiServer::start(answer_with(Vec::new())).await?;

    provider(server.base_url()).stream(&question()).await?;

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

    provider(server.base_url()).stream(&conversation).await?;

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
    let server = FakeOpenAiServer::start(answer_with_events(&[
        message_done(
            "assistant",
            json!([
                { "type": "output_text", "text": "17 × 23 " },
                { "type": "refusal", "refusal": "ignored" },
                { "type": "output_text", "text": "= 391." },
            ]),
        ),
        completed_response(),
    ]))
    .await?;

    let events = stream_events(&server).await?;

    assert_eq!(
        events,
        [
            ModelEvent::ItemCompleted(ResponseItem::Assistant {
                id: Some("msg_a01".to_owned()),
                text: "17 × 23 = 391.".to_owned(),
            }),
            completed_usage(),
        ]
    );
    Ok(())
}

#[tokio::test]
async fn message_with_only_a_refusal_yields_no_item() -> TestResult {
    let server = FakeOpenAiServer::start(answer_with_events(&[
        message_done(
            "assistant",
            json!([{ "type": "refusal", "refusal": "I can't help with that." }]),
        ),
        completed_response(),
    ]))
    .await?;

    let events = stream_events(&server).await?;

    assert_eq!(events, [completed_usage()]);
    Ok(())
}

#[tokio::test]
async fn message_with_a_role_other_than_assistant_yields_no_item() -> TestResult {
    let server = FakeOpenAiServer::start(answer_with_events(&[
        message_done(
            "user",
            json!([{ "type": "output_text", "text": "Not from the model." }]),
        ),
        completed_response(),
    ]))
    .await?;

    let events = stream_events(&server).await?;

    assert_eq!(events, [completed_usage()]);
    Ok(())
}

/// The `Done` event for [`completed_response`].
fn completed_usage() -> ModelEvent {
    ModelEvent::Done {
        usage: Usage {
            input_tokens: 10,
            output_tokens: 5,
            reasoning_tokens: 2,
        },
    }
}

/// Every event the stream delivers until it ends; fails on the first error.
async fn stream_events(server: &FakeOpenAiServer) -> Result<Vec<ModelEvent>, Box<dyn Error>> {
    let mut stream = provider(server.base_url()).stream(&question()).await?;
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
