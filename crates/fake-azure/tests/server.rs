use std::net::TcpStream;

use fake_azure::{API_KEY, FakeAzure};
use reqwest::StatusCode;

async fn post_responses(server: &FakeAzure, api_key: Option<&str>) -> reqwest::Result<StatusCode> {
    let mut request = reqwest::Client::new()
        .post(format!("{}/openai/v1/responses", server.url()))
        .body("{}");
    if let Some(api_key) = api_key {
        request = request.header("api-key", api_key);
    }
    Ok(request.send().await?.status())
}

#[tokio::test]
async fn request_without_api_key_is_unauthorized() {
    let server = FakeAzure::start().unwrap();

    let status = post_responses(&server, None).await.unwrap();

    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn request_with_wrong_api_key_is_unauthorized() {
    let server = FakeAzure::start().unwrap();

    let status = post_responses(&server, Some("wrong-key")).await.unwrap();

    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn request_with_right_api_key_passes_the_check() {
    let server = FakeAzure::start().unwrap();

    let status = post_responses(&server, Some(API_KEY)).await.unwrap();

    assert_eq!(status, StatusCode::NOT_IMPLEMENTED);
}

#[tokio::test]
async fn other_path_is_not_found() {
    let server = FakeAzure::start().unwrap();

    let response = reqwest::Client::new()
        .post(format!("{}/openai/v1/other", server.url()))
        .header("api-key", API_KEY)
        .send()
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

#[test]
fn dropped_server_stops_listening() {
    let server = FakeAzure::start().unwrap();
    let address = server.url().trim_start_matches("http://").to_owned();

    drop(server);

    assert!(TcpStream::connect(&address).is_err());
}

#[test]
fn taken_port_is_an_error() {
    let server = FakeAzure::start().unwrap();
    let port = server
        .url()
        .rsplit(':')
        .next()
        .unwrap()
        .parse::<u16>()
        .unwrap();

    let result = FakeAzure::start_on(port);

    assert!(result.is_err());
}
