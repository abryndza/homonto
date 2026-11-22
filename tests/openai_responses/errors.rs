use std::time::Duration;

use futures_util::StreamExt;
use serde_json::{Value, json};

use harness::{
    conversation::ResponseItem,
    provider::{ModelEvent, ProviderError},
};

use crate::support::{
    IDLE_TIMEOUT, STREAMED_ANSWER, TestResult, answer_with, answer_with_events, completed_response,
    fake_openai_server::{self, FakeOpenAiServer, Script, Step, in_pieces},
    message_done, provider, provider_with_idle_timeout, question, request, sse,
};

#[tokio::test]
async fn http_401_is_auth_error_returned_from_stream() -> TestResult {
    let server = FakeOpenAiServer::start(http_error(
        401,
        r#"{"error":{"code":"401","message":"Access denied due to invalid subscription key."}}"#,
    ))
    .await?;

    let error = stream_error(&server).await;

    assert_eq!(
        error,
        ProviderError::Auth(
            "HTTP 401 Unauthorized: Access denied due to invalid subscription key.".to_owned()
        )
    );
    Ok(())
}

#[tokio::test]
async fn http_403_is_auth_error_returned_from_stream() -> TestResult {
    let server = FakeOpenAiServer::start(http_error(403, "Forbidden")).await?;

    let error = stream_error(&server).await;

    assert!(matches!(error, ProviderError::Auth(_)), "{error:?}");
    Ok(())
}

#[tokio::test]
async fn http_429_is_rate_limited_error_returned_from_stream() -> TestResult {
    let server = FakeOpenAiServer::start(http_error(429, "Too Many Requests")).await?;

    let error = stream_error(&server).await;

    assert!(matches!(error, ProviderError::RateLimited(_)), "{error:?}");
    Ok(())
}

#[tokio::test]
async fn http_429_with_insufficient_quota_code_is_quota_exceeded_error() -> TestResult {
    let server = FakeOpenAiServer::start(http_error(
        429,
        r#"{"error":{"code":"insufficient_quota","message":"You exceeded your current quota."}}"#,
    ))
    .await?;

    let error = stream_error(&server).await;

    assert!(
        matches!(error, ProviderError::QuotaExceeded(_)),
        "{error:?}"
    );
    Ok(())
}

#[tokio::test]
async fn http_500_is_unavailable_error_returned_from_stream() -> TestResult {
    let server = FakeOpenAiServer::start(http_error(500, "")).await?;

    let error = stream_error(&server).await;

    assert!(matches!(error, ProviderError::Unavailable(_)), "{error:?}");
    Ok(())
}

#[tokio::test]
async fn connection_failure_is_unavailable_error_returned_from_stream() -> TestResult {
    let base_url = fake_openai_server::unused_base_url().await?;

    let error = provider(&base_url).stream(request(&question())).await.err();

    assert!(
        matches!(error, Some(ProviderError::Unavailable(_))),
        "{error:?}"
    );
    Ok(())
}

#[tokio::test]
async fn failed_response_with_rate_limit_exceeded_is_rate_limited_error_in_stream() -> TestResult {
    let server = FakeOpenAiServer::start(answer_with_events(&[failed_response(
        "rate_limit_exceeded",
        "Rate limit reached for gpt-5.1 on tokens per min (TPM).",
    )]))
    .await?;

    let results = stream_results(&server).await?;

    assert_eq!(
        results,
        [Err(ProviderError::RateLimited(
            "Rate limit reached for gpt-5.1 on tokens per min (TPM).".to_owned()
        ))]
    );
    Ok(())
}

#[tokio::test]
async fn failed_response_with_insufficient_quota_is_quota_exceeded_error_in_stream() -> TestResult {
    let server = FakeOpenAiServer::start(answer_with_events(&[failed_response(
        "insufficient_quota",
        "You exceeded your current quota.",
    )]))
    .await?;

    let results = stream_results(&server).await?;

    assert_eq!(
        results,
        [Err(ProviderError::QuotaExceeded(
            "You exceeded your current quota.".to_owned()
        ))]
    );
    Ok(())
}

#[tokio::test]
async fn failed_response_with_context_length_exceeded_is_context_too_long_error_in_stream()
-> TestResult {
    let server = FakeOpenAiServer::start(answer_with_events(&[failed_response(
        "context_length_exceeded",
        "Your input exceeds the context window of this model.",
    )]))
    .await?;

    let results = stream_results(&server).await?;

    assert_eq!(
        results,
        [Err(ProviderError::ContextTooLong(
            "Your input exceeds the context window of this model.".to_owned()
        ))]
    );
    Ok(())
}

#[tokio::test]
async fn failed_response_with_unknown_code_is_other_error_in_stream() -> TestResult {
    let server = FakeOpenAiServer::start(answer_with_events(&[failed_response(
        "server_error",
        "The server had an error.",
    )]))
    .await?;

    let results = stream_results(&server).await?;

    assert_eq!(
        results,
        [Err(ProviderError::Other(
            "The server had an error.".to_owned()
        ))]
    );
    Ok(())
}

#[tokio::test]
async fn error_event_is_classified_by_its_code_in_stream() -> TestResult {
    let server = FakeOpenAiServer::start(answer_with_events(&[error_event(
        "rate_limit_exceeded",
        "Too many requests.",
    )]))
    .await?;

    let results = stream_results(&server).await?;

    assert_eq!(
        results,
        [Err(ProviderError::RateLimited(
            "Too many requests.".to_owned()
        ))]
    );
    Ok(())
}

#[tokio::test]
async fn error_event_with_context_length_exceeded_is_context_too_long_error_in_stream() -> TestResult
{
    let server = FakeOpenAiServer::start(answer_with_events(&[error_event(
        "context_length_exceeded",
        "Your input exceeds the context window of this model.",
    )]))
    .await?;

    let results = stream_results(&server).await?;

    assert_eq!(
        results,
        [Err(ProviderError::ContextTooLong(
            "Your input exceeds the context window of this model.".to_owned()
        ))]
    );
    Ok(())
}

#[tokio::test]
async fn error_event_with_insufficient_quota_is_quota_exceeded_error_in_stream() -> TestResult {
    let server = FakeOpenAiServer::start(answer_with_events(&[error_event(
        "insufficient_quota",
        "You exceeded your current quota.",
    )]))
    .await?;

    let results = stream_results(&server).await?;

    assert_eq!(
        results,
        [Err(ProviderError::QuotaExceeded(
            "You exceeded your current quota.".to_owned()
        ))]
    );
    Ok(())
}

#[tokio::test]
async fn incomplete_response_is_incomplete_error_with_reason_in_stream() -> TestResult {
    let server = FakeOpenAiServer::start(answer_with_events(&[json!({
        "type": "response.incomplete",
        "response": {
            "id": "resp_codex03",
            "incomplete_details": { "reason": "max_output_tokens" },
            "output": [],
        },
    })]))
    .await?;

    let results = stream_results(&server).await?;

    assert_eq!(
        results,
        [Err(ProviderError::Incomplete {
            reason: "max_output_tokens".to_owned()
        })]
    );
    Ok(())
}

#[tokio::test]
async fn unparsable_event_data_is_invalid_response_error_in_stream() -> TestResult {
    let server = FakeOpenAiServer::start(answer_with(vec![Step::Send(
        b"data: {not json\n\n".to_vec(),
    )]))
    .await?;

    let results = stream_results(&server).await?;

    assert!(
        matches!(results.as_slice(), [Err(ProviderError::InvalidResponse(_))]),
        "{results:?}"
    );
    Ok(())
}

#[tokio::test]
async fn stream_closed_before_completed_keeps_earlier_item_and_ends_with_stream_closed_error()
-> TestResult {
    let server = FakeOpenAiServer::start(answer_with_events(&[message_done(
        "assistant",
        &json!([{ "type": "output_text", "text": "Hello" }]),
    )]))
    .await?;

    let results = stream_results(&server).await?;

    assert_eq!(
        results,
        [
            Ok(ModelEvent::ItemCompleted(ResponseItem::Assistant {
                id: Some("msg_a01".to_owned()),
                text: "Hello".to_owned(),
            })),
            Err(ProviderError::StreamClosed),
        ]
    );
    Ok(())
}

#[tokio::test]
async fn connection_reset_mid_stream_keeps_earlier_chunk_and_ends_with_unavailable_error_naming_the_cause()
-> TestResult {
    let server = FakeOpenAiServer::start(answer_with(vec![
        Step::Send(sse(&[text_delta("Hello")])),
        // Lets the client read the chunk before the reset discards unread data.
        Step::Wait(Duration::from_millis(50)),
        Step::Reset,
    ]))
    .await?;

    let results = stream_results(&server).await?;

    let [Ok(chunk), Err(ProviderError::Unavailable(message))] = results.as_slice() else {
        panic!("expected a chunk and then an Unavailable error, got {results:?}");
    };
    assert_eq!(chunk, &ModelEvent::TextChunk("Hello".to_owned()));
    assert!(
        message.contains("reset"),
        "the message hides the cause: {message}"
    );
    Ok(())
}

#[tokio::test]
async fn nothing_arrives_in_stream_after_an_error() -> TestResult {
    let server = FakeOpenAiServer::start(answer_with_events(&[
        failed_response("server_error", "The server had an error."),
        text_delta("Hello"),
        message_done(
            "assistant",
            &json!([{ "type": "output_text", "text": "Hello" }]),
        ),
        completed_response(),
    ]))
    .await?;

    let results = stream_results(&server).await?;

    assert_eq!(
        results,
        [Err(ProviderError::Other(
            "The server had an error.".to_owned()
        ))]
    );
    Ok(())
}

#[tokio::test]
async fn pause_longer_than_idle_timeout_is_timeout_error_in_stream() -> TestResult {
    let server = FakeOpenAiServer::start(answer_with(vec![
        Step::Send(sse(&[text_delta("Hello")])),
        Step::Wait(IDLE_TIMEOUT * 3),
        Step::Send(sse(&[completed_response()])),
    ]))
    .await?;

    let results = stream_results(&server).await?;

    assert_eq!(
        results,
        [
            Ok(ModelEvent::TextChunk("Hello".to_owned())),
            Err(ProviderError::Timeout),
        ]
    );
    Ok(())
}

#[tokio::test]
async fn no_response_headers_within_idle_timeout_is_timeout_error_returned_from_stream()
-> TestResult {
    let server = FakeOpenAiServer::start(answer_with(vec![Step::Wait(IDLE_TIMEOUT * 3)])).await?;

    let error = stream_error(&server).await;

    assert_eq!(error, ProviderError::Timeout);
    Ok(())
}

#[tokio::test]
async fn error_body_stalling_longer_than_idle_timeout_is_timeout_error_returned_from_stream()
-> TestResult {
    let server = FakeOpenAiServer::start(Script {
        status: 500,
        steps: vec![
            Step::Send(br#"{"error":"#.to_vec()),
            Step::Wait(IDLE_TIMEOUT * 3),
        ],
    })
    .await?;

    let error = stream_error(&server).await;

    assert_eq!(error, ProviderError::Timeout);
    Ok(())
}

#[tokio::test]
async fn slow_stream_with_pauses_shorter_than_idle_timeout_completes() -> TestResult {
    let pause = IDLE_TIMEOUT / 2;
    let server =
        FakeOpenAiServer::start(answer_with(in_pieces(STREAMED_ANSWER, 4000, pause))).await?;

    let results = stream_results(&server).await?;

    assert!(results.len() > 1, "{results:?}");
    assert!(results.iter().all(Result::is_ok), "{results:?}");
    assert!(
        matches!(results.last(), Some(Ok(ModelEvent::Done { .. }))),
        "{results:?}"
    );
    Ok(())
}

#[tokio::test]
async fn dropping_the_stream_mid_response_closes_the_connection() -> TestResult {
    let server = FakeOpenAiServer::start(answer_with(vec![
        Step::Send(sse(&[text_delta("Hello")])),
        Step::WaitForClientClose,
    ]))
    .await?;
    // Long enough that only the drop, not the idle timeout, can close the connection.
    let provider = provider_with_idle_timeout(server.base_url(), Duration::from_secs(60));
    let mut stream = provider.stream(request(&question())).await?;
    assert_eq!(
        stream.next().await,
        Some(Ok(ModelEvent::TextChunk("Hello".to_owned())))
    );

    drop(stream);

    tokio::time::timeout(Duration::from_secs(5), server.client_closed()).await?;
    Ok(())
}

#[tokio::test]
async fn stream_ends_right_after_done_while_the_connection_stays_open() -> TestResult {
    let server = FakeOpenAiServer::start(answer_with(vec![
        Step::Send(sse(&[text_delta("Hello"), completed_response()])),
        Step::WaitForClientClose,
    ]))
    .await?;
    // Long enough that only the end after `Done`, not the idle timeout, can end the stream.
    let provider = provider_with_idle_timeout(server.base_url(), Duration::from_secs(60));
    let mut stream = provider.stream(request(&question())).await?;

    let mut results = Vec::new();
    while let Some(result) = tokio::time::timeout(Duration::from_secs(5), stream.next()).await? {
        results.push(result);
    }

    let [Ok(chunk), Ok(ModelEvent::Done { .. })] = results.as_slice() else {
        panic!("expected a chunk and then Done, got {results:?}");
    };
    assert_eq!(chunk, &ModelEvent::TextChunk("Hello".to_owned()));
    Ok(())
}

fn text_delta(delta: &str) -> Value {
    json!({ "type": "response.output_text.delta", "delta": delta })
}

fn error_event(code: &str, message: &str) -> Value {
    json!({
        "type": "error",
        "code": code,
        "message": message,
        "param": null,
        "sequence_number": 1,
    })
}

/// `response.failed` as Codex's tests send it.
fn failed_response(code: &str, message: &str) -> Value {
    json!({
        "type": "response.failed",
        "sequence_number": 3,
        "response": {
            "id": "resp_codex01",
            "object": "response",
            "status": "failed",
            "error": { "code": code, "message": message },
            "usage": null,
        },
    })
}

async fn stream_results(
    server: &FakeOpenAiServer,
) -> Result<Vec<Result<ModelEvent, ProviderError>>, ProviderError> {
    let mut stream = provider(server.base_url())
        .stream(request(&question()))
        .await?;
    let mut results = Vec::new();
    while let Some(result) = stream.next().await {
        results.push(result);
    }
    Ok(results)
}

fn http_error(status: u16, body: &str) -> Script {
    Script {
        status,
        steps: vec![Step::Send(body.as_bytes().to_vec())],
    }
}

/// The error that `stream` itself returns.
async fn stream_error(server: &FakeOpenAiServer) -> ProviderError {
    match provider(server.base_url())
        .stream(request(&question()))
        .await
    {
        Ok(_) => panic!("expected stream to fail before streaming"),
        Err(error) => error,
    }
}
