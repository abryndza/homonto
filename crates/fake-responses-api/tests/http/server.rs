use std::net::TcpStream;

use crate::support::{post, post_with_key, raw, start};
use fake_responses_api::{API_KEY, FakeResponsesApi, Record, Reply, Scenario};
use reqwest::StatusCode;

#[tokio::test]
async fn request_without_api_key_is_unauthorized() {
    let server = start([]);

    let response = post_with_key(&server, None).await;

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn request_with_wrong_api_key_is_unauthorized() {
    let server = start([]);

    let response = post_with_key(&server, Some("wrong-key")).await;

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn unauthorized_reply_has_the_azure_error_code() {
    let server = start([]);

    let response = post_with_key(&server, Some("wrong-key")).await;

    assert_eq!(response.headers()["content-type"], "application/json");
    let body: serde_json::Value = serde_json::from_str(&response.text().await.unwrap()).unwrap();
    assert_eq!(
        body.pointer("/error/code")
            .and_then(serde_json::Value::as_str),
        Some("401")
    );
}

#[tokio::test]
async fn unauthorized_request_does_not_use_up_a_reply() {
    let server = start([Reply::stream(vec![raw("hello")])]);
    post_with_key(&server, Some("wrong-key")).await;

    let response = post_with_key(&server, Some(API_KEY)).await;

    assert_eq!(response.text().await.unwrap(), "hello");
}

#[tokio::test]
async fn other_path_is_not_found() {
    let server = start([]);

    let response = reqwest::Client::new()
        .post(format!("{}/openai/v1/other", server.url()))
        .header("api-key", API_KEY)
        .send()
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn request_after_the_last_reply_is_a_server_error() {
    let server = start([
        Reply::stream(vec![raw("one")]),
        Reply::stream(vec![raw("two")]),
    ]);
    post(&server).await;
    post(&server).await;

    let response = post(&server).await;

    assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    let body = response.text().await.unwrap();
    assert!(
        body.contains("2 replies"),
        "the body names how many were served: {body}"
    );
}

#[test]
fn dropped_server_stops_listening() {
    let server = start([]);
    let address = server.url().trim_start_matches("http://").to_owned();

    drop(server);

    assert!(TcpStream::connect(&address).is_err());
}

#[test]
fn taken_port_is_an_error() {
    let server = start([]);
    let port = server
        .url()
        .rsplit(':')
        .next()
        .unwrap()
        .parse::<u16>()
        .unwrap();

    let result = FakeResponsesApi::start_on(Scenario::new([]), port, Record::InMemory);

    assert!(result.is_err());
}
