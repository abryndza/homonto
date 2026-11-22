use std::sync::Arc;

use futures_util::StreamExt;
use serde_json::{Value, json};

use harness::provider::{ModelEvent, Provider, openai_responses::OpenAiResponsesConfig};

use crate::support::{
    History, TestResult, answer_with_events, completed_response,
    fake_openai_server::FakeOpenAiServer, message_done, provider, provider_from, question, request,
    run_turn, test_config, user,
};

#[tokio::test]
async fn completed_response_ends_with_done_carrying_a_cursor() -> TestResult {
    let server = FakeOpenAiServer::start(answer_with_events(&[completed_response()])).await?;

    let mut stream = provider(server.base_url())
        .stream(request(&question()))
        .await?;
    let done = stream.next().await.ok_or("an event")??;

    assert!(
        matches!(
            done,
            ModelEvent::Done {
                cursor: Some(_),
                ..
            }
        ),
        "expected Done with a cursor, got {done:?}"
    );
    Ok(())
}

#[tokio::test]
async fn cursor_from_a_provider_with_another_endpoint_sends_the_full_history() -> TestResult {
    let first_server = FakeOpenAiServer::start(answered()).await?;
    let mut history = answered_question(&provider(first_server.base_url())).await?;
    let other_server = FakeOpenAiServer::start(answered()).await?;

    history.items.push(user("A 17*24?"));
    let sent = history.items.len();
    run_turn(provider(other_server.base_url()).as_ref(), &mut history).await?;

    assert_full_history(&other_server.single_request().body, sent);
    Ok(())
}

#[tokio::test]
async fn cursor_from_a_provider_with_another_model_sends_the_full_history() -> TestResult {
    let server = FakeOpenAiServer::start(answered()).await?;
    let mut history = answered_question(&provider(server.base_url())).await?;
    let other_model = provider_from(OpenAiResponsesConfig {
        model: "other-model".to_owned(),
        ..test_config(server.base_url())
    });

    history.items.push(user("A 17*24?"));
    let sent = history.items.len();
    run_turn(other_model.as_ref(), &mut history).await?;

    let [_, second] = two_requests(&server)?;
    assert_full_history(&second, sent);
    Ok(())
}

#[tokio::test]
async fn cursor_from_a_provider_with_another_reasoning_effort_sends_the_full_history() -> TestResult
{
    let server = FakeOpenAiServer::start(answered()).await?;
    let mut history = answered_question(&provider(server.base_url())).await?;
    let other_effort = provider_from(OpenAiResponsesConfig {
        reasoning_effort: "low".to_owned(),
        ..test_config(server.base_url())
    });

    history.items.push(user("A 17*24?"));
    let sent = history.items.len();
    run_turn(other_effort.as_ref(), &mut history).await?;

    let [_, second] = two_requests(&server)?;
    assert_full_history(&second, sent);
    Ok(())
}

#[tokio::test]
async fn cursor_covering_more_items_than_the_request_has_sends_the_full_history() -> TestResult {
    let server = FakeOpenAiServer::start(answered()).await?;
    let provider = provider(server.base_url());
    let mut history = answered_question(&provider).await?;

    // The question and the answer "391" are held by the API; drop the answer.
    history.items.truncate(1);
    run_turn(provider.as_ref(), &mut history).await?;

    let [_, second] = two_requests(&server)?;
    assert_full_history(&second, 1);
    Ok(())
}

/// Answers "391" to every request.
fn answered() -> crate::support::fake_openai_server::Script {
    answer_with_events(&[
        message_done(
            "assistant",
            &json!([{ "type": "output_text", "text": "391" }]),
        ),
        completed_response(),
    ])
}

/// The question and the answer from `provider`, with the cursor of that response.
async fn answered_question(
    provider: &Arc<dyn Provider>,
) -> Result<History, Box<dyn std::error::Error>> {
    let mut history = History::of(question());
    run_turn(provider.as_ref(), &mut history).await?;
    Ok(history)
}

fn two_requests(server: &FakeOpenAiServer) -> Result<[Value; 2], &'static str> {
    let bodies: Vec<Value> = server
        .take_requests()
        .into_iter()
        .map(|request| request.body)
        .collect();
    bodies.try_into().map_err(|_| "two requests")
}

/// No `previous_response_id`, and the system prompt followed by all `item_count` items.
fn assert_full_history(body: &Value, item_count: usize) {
    assert_eq!(body.get("previous_response_id"), None);
    let input = body["input"].as_array().expect("input array");
    assert_eq!(input.len(), item_count + 1);
    assert_eq!(input[0]["role"], json!("developer"));
}
