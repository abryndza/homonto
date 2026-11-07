//! Error classification, idle timeout and cancellation of `OpenAiResponsesProvider::stream`,
//! tested against the fake OpenAI server.

mod common;

use std::time::Duration;

use common::fake_openai::{FakeOpenAi, Script, Step};
use harness::conversation::{Conversation, ResponseItem};
use harness::provider::openai_responses::{OpenAiResponsesConfig, OpenAiResponsesProvider};
use harness::provider::{ModelEvent, ModelEventStream, Provider, ProviderError};

const IDLE: Duration = Duration::from_millis(200);

fn provider_for(server: &FakeOpenAi) -> OpenAiResponsesProvider {
    OpenAiResponsesProvider::new(OpenAiResponsesConfig {
        base_url: server.base_url().to_string(),
        api_key: "test-key".to_string(),
        idle_timeout: IDLE,
    })
}

fn conversation() -> Conversation {
    Conversation {
        system_prompt: "You are a helpful assistant.".to_string(),
        items: vec![ResponseItem::User {
            text: "Hi".to_string(),
        }],
    }
}

fn status_script(status: u16) -> Script {
    Script::status(status, br#"{"error":{"message":"nope","code":"whatever"}}"#)
}

/// Error returned by `stream` itself; panics if the stream starts.
async fn start_error(script: Script) -> ProviderError {
    let server = FakeOpenAi::start(script).await;
    let provider = provider_for(&server);
    provider
        .stream(&conversation())
        .await
        .expect_err("stream must fail before streaming")
}

/// One SSE event with the given JSON `data` (the provider routes by the JSON `type`).
fn sse(data: &str) -> Step {
    Step::Send(format!("data: {data}\n\n").into_bytes())
}

fn failed(code: &str) -> Step {
    sse(&format!(
        r#"{{"type":"response.failed","sequence_number":3,"response":{{"id":"resp_x","status":"failed","error":{{"code":"{code}","message":"message for {code}"}}}}}}"#
    ))
}

fn assistant_item(text: &str) -> Step {
    sse(&format!(
        r#"{{"type":"response.output_item.done","item":{{"id":"msg_1","type":"message","role":"assistant","content":[{{"type":"output_text","text":"{text}"}}]}}}}"#
    ))
}

/// Starts the stream (which must succeed) and collects everything until the channel closes.
async fn collect(steps: Vec<Step>) -> Vec<Result<ModelEvent, ProviderError>> {
    let server = FakeOpenAi::start(Script::ok(steps)).await;
    let provider = provider_for(&server);
    let mut stream = provider
        .stream(&conversation())
        .await
        .expect("stream starts");
    let mut events = Vec::new();
    while let Some(event) = stream.recv().await {
        events.push(event);
    }
    events
}

/// The single error a stream delivers; panics unless it is the only event.
async fn only_error(steps: Vec<Step>) -> ProviderError {
    let mut events = collect(steps).await;
    assert_eq!(events.len(), 1, "{events:?}");
    events.remove(0).expect_err("an error")
}

#[tokio::test]
async fn response_failed_with_rate_limit_code_is_rate_limited_in_channel() {
    let error = only_error(vec![failed("rate_limit_exceeded")]).await;
    assert!(matches!(error, ProviderError::RateLimited(_)), "{error:?}");
    assert!(
        error
            .to_string()
            .contains("message for rate_limit_exceeded")
    );
}

#[tokio::test]
async fn response_failed_with_insufficient_quota_is_quota_exceeded_in_channel() {
    let error = only_error(vec![failed("insufficient_quota")]).await;
    assert!(
        matches!(error, ProviderError::QuotaExceeded(_)),
        "{error:?}"
    );
}

#[tokio::test]
async fn response_failed_with_context_length_exceeded_is_context_too_long_in_channel() {
    let error = only_error(vec![failed("context_length_exceeded")]).await;
    assert!(
        matches!(error, ProviderError::ContextTooLong(_)),
        "{error:?}"
    );
}

#[tokio::test]
async fn response_failed_with_unknown_code_is_other_in_channel() {
    let error = only_error(vec![failed("server_error")]).await;
    assert!(matches!(error, ProviderError::Other(_)), "{error:?}");
    assert!(error.to_string().contains("message for server_error"));
}

#[tokio::test]
async fn error_event_is_classified_by_its_code_in_channel() {
    let error_event = |code: &str| {
        sse(&format!(
            r#"{{"type":"error","code":"{code}","message":"message for {code}","param":null,"sequence_number":2}}"#
        ))
    };
    let error = only_error(vec![error_event("rate_limit_exceeded")]).await;
    assert!(matches!(error, ProviderError::RateLimited(_)), "{error:?}");
    assert!(
        error
            .to_string()
            .contains("message for rate_limit_exceeded")
    );

    let error = only_error(vec![error_event("something_else")]).await;
    assert!(matches!(error, ProviderError::Other(_)), "{error:?}");
}

#[tokio::test]
async fn response_incomplete_carries_the_reason_in_channel() {
    let incomplete = sse(
        r#"{"type":"response.incomplete","response":{"id":"resp_x","incomplete_details":{"reason":"max_output_tokens"},"output":[]}}"#,
    );
    let error = only_error(vec![incomplete]).await;
    assert_eq!(
        error,
        ProviderError::Incomplete {
            reason: "max_output_tokens".to_string()
        }
    );
}

fn assistant_event(text: &str) -> ModelEvent {
    ModelEvent::ItemCompleted(ResponseItem::Assistant {
        id: Some("msg_1".to_string()),
        text: text.to_string(),
    })
}

#[tokio::test]
async fn unparsable_data_is_invalid_response_in_channel() {
    let error = only_error(vec![sse("this is not json")]).await;
    assert!(
        matches!(error, ProviderError::InvalidResponse(_)),
        "{error:?}"
    );
}

#[tokio::test]
async fn stream_closed_before_completed_keeps_earlier_items() {
    let events = collect(vec![assistant_item("hello")]).await;
    assert_eq!(
        events,
        vec![
            Ok(assistant_event("hello")),
            Err(ProviderError::StreamClosed)
        ]
    );
}

#[tokio::test]
async fn nothing_arrives_after_an_error() {
    let events = collect(vec![
        assistant_item("before"),
        failed("rate_limit_exceeded"),
        assistant_item("after"),
        sse(r#"{"type":"response.output_text.delta","delta":"late"}"#),
    ])
    .await;
    assert_eq!(events.len(), 2, "{events:?}");
    assert_eq!(events[0], Ok(assistant_event("before")));
    assert!(matches!(events[1], Err(ProviderError::RateLimited(_))));
}

#[tokio::test]
async fn pause_longer_than_idle_timeout_is_timeout_and_keeps_earlier_items() {
    let events = collect(vec![assistant_item("hello"), Step::Wait(IDLE * 5)]).await;
    assert_eq!(
        events,
        vec![Ok(assistant_event("hello")), Err(ProviderError::Timeout)]
    );
}

#[tokio::test]
async fn slow_but_steady_stream_completes() {
    let sse = common::stream_answer_sse();
    let steps = common::fake_openai::pieces(&sse, sse.len() / 5 + 1, IDLE / 2);
    let started = std::time::Instant::now();

    let events = collect(steps).await;

    assert!(
        started.elapsed() > IDLE,
        "total time must exceed the idle timeout"
    );
    assert!(
        events.iter().all(Result::is_ok),
        "unexpected error: {events:?}"
    );
    assert!(matches!(events.last(), Some(Ok(ModelEvent::Done { .. }))));
}

#[tokio::test]
async fn dropping_the_receiver_closes_the_connection() {
    // The server stalls mid-stream; the long idle timeout rules out a timeout closing it.
    let steps = vec![
        sse(r#"{"type":"response.output_text.delta","delta":"Hel"}"#),
        Step::Wait(Duration::from_secs(60)),
    ];
    let server = FakeOpenAi::start(Script::ok(steps)).await;
    let provider = OpenAiResponsesProvider::new(OpenAiResponsesConfig {
        base_url: server.base_url().to_string(),
        api_key: "test-key".to_string(),
        idle_timeout: Duration::from_secs(60),
    });
    let mut stream: ModelEventStream = provider.stream(&conversation()).await.unwrap();
    let first = stream.recv().await;
    assert_eq!(first, Some(Ok(ModelEvent::TextChunk("Hel".to_string()))));
    assert_eq!(server.closed_connections(), 0);

    drop(stream);

    assert!(
        server
            .wait_for_closed_connections(1, Duration::from_secs(5))
            .await,
        "server did not see the connection close"
    );
}

#[tokio::test]
async fn http_401_is_auth_error_from_stream() {
    assert!(matches!(
        start_error(status_script(401)).await,
        ProviderError::Auth(_)
    ));
}

#[tokio::test]
async fn http_403_is_auth_error_from_stream() {
    assert!(matches!(
        start_error(status_script(403)).await,
        ProviderError::Auth(_)
    ));
}

#[tokio::test]
async fn http_429_is_rate_limited_from_stream() {
    assert!(matches!(
        start_error(status_script(429)).await,
        ProviderError::RateLimited(_)
    ));
}

#[tokio::test]
async fn http_5xx_is_unavailable_from_stream() {
    for status in [500, 503] {
        assert!(
            matches!(
                start_error(status_script(status)).await,
                ProviderError::Unavailable(_)
            ),
            "status {status}"
        );
    }
}

#[tokio::test]
async fn http_error_message_contains_the_response_body() {
    let error = start_error(status_script(401)).await;
    assert!(error.to_string().contains("nope"), "{error}");
}

#[tokio::test]
async fn connection_failure_is_unavailable_from_stream() {
    // Bind to get a free port, then close the listener so connecting is refused.
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base_url = format!("http://{}", listener.local_addr().unwrap());
    drop(listener);
    let provider = OpenAiResponsesProvider::new(OpenAiResponsesConfig {
        base_url,
        api_key: "test-key".to_string(),
        idle_timeout: IDLE,
    });

    let error = provider.stream(&conversation()).await.unwrap_err();

    assert!(matches!(error, ProviderError::Unavailable(_)), "{error:?}");
}

#[tokio::test]
async fn server_silent_after_request_is_timeout_from_stream() {
    let server = FakeOpenAi::start(Script::delayed_head(IDLE * 20)).await;
    let provider = provider_for(&server);

    let started = std::time::Instant::now();
    let error = provider.stream(&conversation()).await.unwrap_err();

    assert_eq!(error, ProviderError::Timeout);
    assert!(started.elapsed() < IDLE * 10, "timeout fired too late");
}

fn error_body(code: &str) -> Vec<u8> {
    format!(r#"{{"error":{{"message":"msg for {code}","code":"{code}"}}}}"#).into_bytes()
}

#[tokio::test]
async fn http_429_with_insufficient_quota_is_quota_exceeded() {
    let error = start_error(Script::status(429, &error_body("insufficient_quota"))).await;
    assert!(
        matches!(error, ProviderError::QuotaExceeded(_)),
        "{error:?}"
    );
    assert!(error.to_string().contains("msg for insufficient_quota"));
}

#[tokio::test]
async fn http_400_with_context_length_exceeded_is_context_too_long() {
    let error = start_error(Script::status(400, &error_body("context_length_exceeded"))).await;
    assert!(
        matches!(error, ProviderError::ContextTooLong(_)),
        "{error:?}"
    );
}

#[tokio::test]
async fn http_400_with_rate_limit_exceeded_code_is_rate_limited() {
    let error = start_error(Script::status(400, &error_body("rate_limit_exceeded"))).await;
    assert!(matches!(error, ProviderError::RateLimited(_)), "{error:?}");
}

#[tokio::test]
async fn http_error_code_at_top_level_of_body_is_used() {
    let body = br#"{"code":"context_length_exceeded","message":"too long"}"#;
    let error = start_error(Script::status(400, body)).await;
    assert!(
        matches!(error, ProviderError::ContextTooLong(_)),
        "{error:?}"
    );
}

#[tokio::test]
async fn http_error_code_wins_over_status() {
    let error = start_error(Script::status(503, &error_body("insufficient_quota"))).await;
    assert!(
        matches!(error, ProviderError::QuotaExceeded(_)),
        "{error:?}"
    );
}

#[tokio::test]
async fn http_400_with_unknown_code_or_non_json_body_is_other() {
    for body in [&error_body("invalid_prompt")[..], b"<html>bad</html>"] {
        let error = start_error(Script::status(400, body)).await;
        assert!(matches!(error, ProviderError::Other(_)), "{error:?}");
    }
}
