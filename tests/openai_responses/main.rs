#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "test helpers fail the test by panicking"
)]

mod errors;
mod support;

use std::{error::Error, time::Duration};

use futures_util::StreamExt;
use serde_json::json;

use harness::{
    conversation::{Conversation, ResponseItem},
    provider::{ModelEvent, Provider, Usage, openai_responses::OpenAiResponsesConfig},
};
use support::{
    STREAMED_ANSWER, STREAMED_FUNCTION_CALL, TestResult, answer_with, answer_with_events,
    completed_response,
    fake_openai_server::{FakeOpenAiServer, in_pieces},
    message_done, provider, provider_from, question, test_config,
};

const STREAMED_ANSWER_SUMMARY: &str = "**Calculating multiplication in Polish**\n\nThe user asked, \"Ile to 17*23?\" which means \"How much is 17*23?\" This is a straightforward multiplication problem. The answer is 391, and I could break it down briefly: calculating 17 * 20 gives 340, and then 17 * 3 equals 51. Adding these two together results in 391. I’ll ensure to keep the answer concise and provide it in Polish. Let’s finalize this!";

#[tokio::test]
async fn streamed_answer_yields_reasoning_summary_then_reasoning_then_text_chunks_then_assistant_message_then_done()
-> TestResult {
    let server = FakeOpenAiServer::start(answer_with(in_pieces(
        STREAMED_ANSWER,
        700,
        Duration::from_millis(1),
    )))
    .await?;

    let events = stream_events(&server).await?;

    let text = "17 × 23 = 391.\n\n(17×20 = 340; 17×3 = 51; 340 + 51 = 391)";
    let [started, finished, reasoning, chunks @ .., item, done] = events.as_slice() else {
        panic!("expected a reasoning summary, reasoning, chunks, an item and done, got {events:?}");
    };
    assert_eq!(started, &ModelEvent::ReasoningPartStarted);
    assert_eq!(
        finished,
        &ModelEvent::ReasoningPartFinished(STREAMED_ANSWER_SUMMARY.to_owned())
    );
    assert_eq!(
        reasoning,
        &ModelEvent::ItemCompleted(ResponseItem::Reasoning {
            id: Some("rs_a01".to_owned()),
            encrypted: "ENCRYPTED_REASONING_PLACEHOLDER_a02".to_owned(),
            summary: vec![STREAMED_ANSWER_SUMMARY.to_owned()],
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
            response_id: "resp_a01".to_owned(),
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

    let _events = provider(server.base_url()).stream(&question()).await?;

    assert_eq!(server.single_request().header("api-key"), Some("test-key"));
    Ok(())
}

#[tokio::test]
async fn request_carries_the_model_reasoning_effort_and_summary_of_the_provider_config()
-> TestResult {
    let server = FakeOpenAiServer::start(answer_with(Vec::new())).await?;
    let provider = provider_from(OpenAiResponsesConfig {
        model: "test-model".to_owned(),
        reasoning_effort: "low".to_owned(),
        reasoning_summary: "detailed".to_owned(),
        ..test_config(server.base_url())
    });

    let _events = provider.stream(&question()).await?;

    let body = server.single_request().body;
    assert_eq!(body["model"], json!("test-model"));
    assert_eq!(
        body["reasoning"],
        json!({ "effort": "low", "summary": "detailed" })
    );
    Ok(())
}

#[tokio::test]
async fn provider_built_from_an_endpoint_asks_gpt_5_mini_for_high_reasoning_effort_with_an_auto_summary()
-> TestResult {
    let server = FakeOpenAiServer::start(answer_with(Vec::new())).await?;
    let config = OpenAiResponsesConfig::new(server.base_url().to_owned(), "test-key".to_owned())?;

    let _events = provider_from(config).stream(&question()).await?;

    let body = server.single_request().body;
    assert_eq!(body["model"], json!("gpt-5-mini"));
    assert_eq!(
        body["reasoning"],
        json!({ "effort": "high", "summary": "auto" })
    );
    Ok(())
}

#[tokio::test]
async fn first_request_streams_and_stores_the_response_without_previous_response_id() -> TestResult
{
    let server = FakeOpenAiServer::start(answer_with(Vec::new())).await?;

    let _events = provider(server.base_url()).stream(&question()).await?;

    let body = server.single_request().body;
    assert_eq!(body["stream"], json!(true));
    assert_eq!(body["store"], json!(true));
    assert_eq!(body["include"], json!(["reasoning.encrypted_content"]));
    assert_eq!(body.get("previous_response_id"), None);
    Ok(())
}

#[tokio::test]
async fn request_sends_system_prompt_as_first_developer_message() -> TestResult {
    let server = FakeOpenAiServer::start(answer_with(Vec::new())).await?;

    let _events = provider(server.base_url()).stream(&question()).await?;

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
#[expect(clippy::too_many_lines, reason = "predates the limit")]
async fn request_sends_history_in_order_with_ids_when_present_and_reasoning_summaries() -> TestResult
{
    let server = FakeOpenAiServer::start(answer_with(Vec::new())).await?;
    let conversation = Conversation::new(
        "You are a helpful assistant.".to_owned(),
        vec![
            ResponseItem::User {
                text: "Ile to 17*23?".to_owned(),
            },
            ResponseItem::Reasoning {
                id: Some("rs_a01".to_owned()),
                encrypted: "ENCRYPTED_a".to_owned(),
                summary: vec![
                    "**Multiplying**\n\n17 * 23".to_owned(),
                    "**Checking**".to_owned(),
                ],
            },
            ResponseItem::Assistant {
                id: Some("msg_a01".to_owned()),
                text: "391".to_owned(),
            },
            ResponseItem::Reasoning {
                id: None,
                encrypted: "ENCRYPTED_b".to_owned(),
                summary: Vec::new(),
            },
            ResponseItem::Assistant {
                id: None,
                text: "Still 391".to_owned(),
            },
            ResponseItem::User {
                text: "A 17*24?".to_owned(),
            },
        ],
    );

    let _events = provider(server.base_url()).stream(&conversation).await?;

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
                "summary": [
                    { "type": "summary_text", "text": "**Multiplying**\n\n17 * 23" },
                    { "type": "summary_text", "text": "**Checking**" },
                ],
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
async fn second_request_continues_from_the_first_response_with_only_the_new_items() -> TestResult {
    let server = FakeOpenAiServer::start(answer_with_events(&[
        message_done(
            "assistant",
            &json!([{ "type": "output_text", "text": "391" }]),
        ),
        completed_response(),
    ]))
    .await?;
    let provider = provider(server.base_url());
    let mut conversation = question();
    run_turn(provider.as_ref(), &mut conversation).await?;

    conversation.items.push(ResponseItem::User {
        text: "A 17*24?".to_owned(),
    });
    run_turn(provider.as_ref(), &mut conversation).await?;

    let [_, second] = server
        .take_requests()
        .try_into()
        .map_err(|_| "two requests")?;
    assert_eq!(second.body["previous_response_id"], json!("resp_a01"));
    assert_eq!(
        second.body["input"],
        json!([{
            "type": "message",
            "role": "user",
            "content": [{ "type": "input_text", "text": "A 17*24?" }],
        }])
    );
    Ok(())
}

#[tokio::test]
async fn failed_stream_leaves_the_cursor_and_the_next_request_resends_its_items() -> TestResult {
    let server = FakeOpenAiServer::start_sequence(vec![
        answer_with_events(&[
            message_done(
                "assistant",
                &json!([{ "type": "output_text", "text": "391" }]),
            ),
            completed_response(),
        ]),
        // The stream ends after an item, without `response.completed`.
        answer_with_events(&[message_done(
            "assistant",
            &json!([{ "type": "output_text", "text": "Half an answ" }]),
        )]),
        answer_with_events(&[completed_response()]),
    ])
    .await?;
    let provider = provider(server.base_url());
    let mut conversation = question();
    run_turn(provider.as_ref(), &mut conversation).await?;
    conversation.items.push(ResponseItem::User {
        text: "A 17*24?".to_owned(),
    });

    let failed = run_turn(provider.as_ref(), &mut conversation).await;

    assert!(failed.is_err(), "the second stream should fail");
    assert_eq!(conversation.stored_response_id(), Some("resp_a01"));

    run_turn(provider.as_ref(), &mut conversation).await?;

    let [_, _, third] = server
        .take_requests()
        .try_into()
        .map_err(|_| "three requests")?;
    assert_eq!(third.body["previous_response_id"], json!("resp_a01"));
    assert_eq!(
        third.body["input"],
        json!([
            {
                "type": "message",
                "role": "user",
                "content": [{ "type": "input_text", "text": "A 17*24?" }],
            },
            {
                "id": "msg_a01",
                "type": "message",
                "role": "assistant",
                "content": [{ "type": "output_text", "text": "Half an answ" }],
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
            &json!([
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
async fn reasoning_item_without_a_summary_field_has_an_empty_summary() -> TestResult {
    let server = FakeOpenAiServer::start(answer_with_events(&[
        json!({
            "type": "response.output_item.done",
            "item": { "id": "rs_a01", "type": "reasoning", "encrypted_content": "ENCRYPTED" },
        }),
        completed_response(),
    ]))
    .await?;

    let events = stream_events(&server).await?;

    assert_eq!(
        events,
        [
            ModelEvent::ItemCompleted(ResponseItem::Reasoning {
                id: Some("rs_a01".to_owned()),
                encrypted: "ENCRYPTED".to_owned(),
                summary: Vec::new(),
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
            &json!([{ "type": "refusal", "refusal": "I can't help with that." }]),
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
            &json!([{ "type": "output_text", "text": "Not from the model." }]),
        ),
        completed_response(),
    ]))
    .await?;

    let events = stream_events(&server).await?;

    assert_eq!(events, [completed_usage()]);
    Ok(())
}

#[tokio::test]
async fn streamed_function_call_yields_one_tool_call_item_with_the_full_arguments() -> TestResult {
    let server = FakeOpenAiServer::start(answer_with(in_pieces(
        STREAMED_FUNCTION_CALL,
        700,
        Duration::from_millis(1),
    )))
    .await?;

    let events = stream_events(&server).await?;

    assert_eq!(
        events,
        [
            ModelEvent::ItemCompleted(ResponseItem::Reasoning {
                id: Some("rs_d01".to_owned()),
                encrypted: "ENCRYPTED_REASONING_PLACEHOLDER_d02".to_owned(),
                summary: Vec::new(),
            }),
            ModelEvent::ItemCompleted(ResponseItem::ToolCall {
                id: Some("fc_d01".to_owned()),
                call_id: "call_d01".to_owned(),
                name: "read".to_owned(),
                arguments: r#"{"path":"src/main.rs"}"#.to_owned(),
            }),
            ModelEvent::Done {
                response_id: "resp_d01".to_owned(),
                usage: Usage {
                    input_tokens: 50,
                    output_tokens: 48,
                    reasoning_tokens: 0,
                }
            },
        ]
    );
    Ok(())
}

#[tokio::test]
async fn request_sends_the_tool_specifications_in_strict_mode() -> TestResult {
    let server = FakeOpenAiServer::start(answer_with(Vec::new())).await?;

    let _events = provider(server.base_url()).stream(&question()).await?;

    let body = server.single_request().body;
    let [read] = body["tools"].as_array().ok_or("tools array")?.as_slice() else {
        panic!("expected one tool, got {}", body["tools"]);
    };
    assert_eq!(read["type"], json!("function"));
    assert_eq!(read["name"], json!("read"));
    assert_eq!(read["strict"], json!(true));
    assert_eq!(
        read["parameters"]["required"],
        json!(["path", "offset", "limit"])
    );
    Ok(())
}

#[tokio::test]
async fn request_sends_tool_calls_and_their_answers_as_input_items() -> TestResult {
    let server = FakeOpenAiServer::start(answer_with(Vec::new())).await?;
    let conversation = Conversation::new(
        "You are a helpful assistant.".to_owned(),
        vec![
            ResponseItem::User {
                text: "Read it".to_owned(),
            },
            ResponseItem::ToolCall {
                id: Some("fc_d01".to_owned()),
                call_id: "call_d01".to_owned(),
                name: "read".to_owned(),
                arguments: r#"{"path":"src/main.rs"}"#.to_owned(),
            },
            ResponseItem::ToolAnswer {
                call_id: "call_d01".to_owned(),
                text: "no such file".to_owned(),
                is_error: true,
            },
        ],
    );

    let _events = provider(server.base_url()).stream(&conversation).await?;

    let input = server.single_request().body["input"].clone();
    assert_eq!(
        input.as_array().map(|items| items[2..].to_vec()),
        Some(vec![
            json!({
                "type": "function_call",
                "id": "fc_d01",
                "call_id": "call_d01",
                "name": "read",
                "arguments": r#"{"path":"src/main.rs"}"#,
            }),
            json!({
                "type": "function_call_output",
                "call_id": "call_d01",
                "output": "no such file",
            }),
        ])
    );
    Ok(())
}

/// The `Done` event for [`completed_response`].
fn completed_usage() -> ModelEvent {
    ModelEvent::Done {
        response_id: "resp_a01".to_owned(),
        usage: Usage {
            input_tokens: 10,
            output_tokens: 5,
            reasoning_tokens: 2,
        },
    }
}

/// What the agent does with one turn: adds the completed items to the conversation and
/// records the response once it is done.
async fn run_turn(
    provider: &dyn Provider,
    conversation: &mut Conversation,
) -> Result<(), Box<dyn Error>> {
    let mut stream = provider.stream(conversation).await?;
    while let Some(event) = stream.next().await {
        match event? {
            ModelEvent::TextChunk(_)
            | ModelEvent::ReasoningPartStarted
            | ModelEvent::ReasoningPartFinished(_) => {}
            ModelEvent::ItemCompleted(item) => conversation.items.push(item),
            ModelEvent::Done { response_id, .. } => {
                conversation.record_stored_response(response_id)
            }
        }
    }
    Ok(())
}

/// Every event the stream delivers until it ends; fails on the first error.
async fn stream_events(server: &FakeOpenAiServer) -> Result<Vec<ModelEvent>, Box<dyn Error>> {
    let mut stream = provider(server.base_url()).stream(&question()).await?;
    let mut events = Vec::new();
    while let Some(event) = stream.next().await {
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
            ModelEvent::ItemCompleted(_)
            | ModelEvent::Done { .. }
            | ModelEvent::ReasoningPartStarted
            | ModelEvent::ReasoningPartFinished(_) => None,
        })
        .collect()
}
