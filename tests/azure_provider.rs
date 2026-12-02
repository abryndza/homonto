//! `AzureProvider` against fake-azure: what the server answers goes in, the events of the
//! stream come out.

use std::time::Duration;

use fake_azure::{
    API_KEY, FakeAzure, HeaderMap, HeaderValue, Reply, ResponseSteps, Scenario, StatusCode, Step,
    header,
};
use futures_util::StreamExt;
use homonto::provider::{
    AzureConfig, AzureProvider, ConversationItem, Effort, Input, ModelEvent, Provider,
    ProviderError, Usage,
};
use serde_json::{Value, json};

const MODEL: &str = "gpt-5-mini";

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

#[tokio::test]
async fn a_wrong_key_is_an_auth_error() {
    let server = start([]);
    let config = AzureConfig::new(server.url(), "wrong-key".to_owned()).unwrap();
    let mut provider = AzureProvider::new(reqwest::Client::new(), config, "Be brief.", &[]);

    let (_, error) = answer(&mut provider, "Hi").await;

    assert!(
        matches!(error, Some(ProviderError::Auth { .. })),
        "{error:?}"
    );
}

#[tokio::test]
async fn forbidden_is_an_auth_error() {
    let error = http_error(StatusCode::FORBIDDEN, HeaderMap::new(), &api_error(None)).await;

    assert!(matches!(error, ProviderError::Auth { .. }), "{error:?}");
}

#[tokio::test]
async fn a_known_error_code_wins_over_the_status() {
    let body = api_error(Some("insufficient_quota"));

    let error = http_error(StatusCode::TOO_MANY_REQUESTS, HeaderMap::new(), &body).await;

    assert!(
        matches!(error, ProviderError::QuotaExceeded { .. }),
        "{error:?}"
    );
}

#[tokio::test]
async fn too_many_requests_is_rate_limited_for_as_long_as_retry_after_says() {
    let headers = HeaderMap::from_iter([(header::RETRY_AFTER, HeaderValue::from_static("7"))]);

    let error = http_error(StatusCode::TOO_MANY_REQUESTS, headers, &api_error(None)).await;

    assert!(
        matches!(error, ProviderError::RateLimited { retry_after: Some(after), .. }
            if after == Duration::from_secs(7)),
        "{error:?}"
    );
}

#[tokio::test]
async fn a_server_error_status_is_unavailable() {
    let error = http_error(
        StatusCode::SERVICE_UNAVAILABLE,
        HeaderMap::new(),
        &api_error(None),
    )
    .await;

    assert!(
        matches!(error, ProviderError::Unavailable { .. }),
        "{error:?}"
    );
}

#[tokio::test]
async fn another_error_is_unknown_with_the_message_of_the_api() {
    let body = api_error(Some("DeploymentNotFound"));

    let error = http_error(StatusCode::NOT_FOUND, HeaderMap::new(), &body).await;

    assert!(
        matches!(&error, ProviderError::Unknown { message } if message == "Something went wrong."),
        "{error:?}"
    );
}

#[tokio::test]
async fn an_error_body_that_is_not_json_is_unknown_with_the_body() {
    let error = http_error(StatusCode::BAD_REQUEST, HeaderMap::new(), "Bad Request").await;

    assert!(
        matches!(&error, ProviderError::Unknown { message } if message == "Bad Request"),
        "{error:?}"
    );
}

fn start(replies: impl IntoIterator<Item = Reply>) -> FakeAzure {
    FakeAzure::start(Scenario::new(replies)).unwrap()
}

fn stream(steps: Vec<Step>) -> Reply {
    Reply::Stream {
        status: StatusCode::OK,
        steps,
        chunking: None,
    }
}

fn provider(server: &FakeAzure) -> AzureProvider {
    let config = AzureConfig::new(server.url(), API_KEY.to_owned()).unwrap();
    AzureProvider::new(reqwest::Client::new(), config, "Be brief.", &[])
}

/// Pushes a user message and reads the whole stream: the events, then the error it ended
/// with, if any.
async fn answer(
    provider: &mut AzureProvider,
    message: &str,
) -> (Vec<ModelEvent>, Option<ProviderError>) {
    provider.push(Input::UserMessage(message.to_owned()));
    let mut events = Vec::new();
    let mut stream = match provider.stream(MODEL, Effort::Low).await {
        Ok(stream) => stream,
        Err(error) => return (events, Some(error)),
    };
    while let Some(event) = stream.next().await {
        match event {
            Ok(event) => events.push(event),
            Err(error) => return (events, Some(error)),
        }
    }
    (events, None)
}

/// The error `stream` returns when the server answers with this status, headers and body.
async fn http_error(status: StatusCode, headers: HeaderMap, body: &str) -> ProviderError {
    let server = start([Reply::Json {
        status,
        headers,
        body: body.to_owned(),
    }]);
    let (_, error) = answer(&mut provider(&server), "Hi").await;
    error.unwrap()
}

/// An error body as Azure sends it, with `code` left out when `None`.
fn api_error(code: Option<&str>) -> String {
    let message = "Something went wrong.";
    let error = match code {
        Some(code) => json!({"code": code, "message": message}),
        None => json!({"message": message}),
    };
    json!({ "error": error }).to_string()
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
