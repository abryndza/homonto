use std::{num::NonZeroUsize, time::Duration};

use crate::support::{post, raw, start};
use fake_responses_api::{Chunking, HeaderMap, HeaderValue, Reply, StatusCode, Step, header};

#[tokio::test]
async fn stream_reply_is_an_event_stream_of_its_steps() {
    let server = start([Reply::stream(vec![
        Step::Event {
            event: Some("response.created".to_owned()),
            data: Some("{}".to_owned()),
        },
        raw("data: [DONE]\n\n"),
    ])]);

    let response = post(&server).await;

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()["content-type"], "text/event-stream");
    assert_eq!(
        response.text().await.unwrap(),
        "event: response.created\ndata: {}\n\ndata: [DONE]\n\n"
    );
}

#[tokio::test]
async fn json_reply_has_its_status_headers_and_body() {
    let server = start([Reply::Json {
        status: StatusCode::TOO_MANY_REQUESTS,
        headers: HeaderMap::from_iter([(header::RETRY_AFTER, HeaderValue::from_static("7"))]),
        body: r#"{"error":{"code":"429"}}"#.to_owned(),
    }]);

    let response = post(&server).await;

    assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(response.headers()["content-type"], "application/json");
    assert_eq!(response.headers()["retry-after"], "7");
    assert_eq!(
        response.text().await.unwrap(),
        r#"{"error":{"code":"429"}}"#
    );
}

#[tokio::test]
async fn replies_answer_requests_in_order() {
    let server = start([
        Reply::stream(vec![raw("one")]),
        Reply::stream(vec![raw("two")]),
    ]);

    let first = post(&server).await.text().await.unwrap();
    let second = post(&server).await.text().await.unwrap();

    assert_eq!((first.as_str(), second.as_str()), ("one", "two"));
}

#[tokio::test]
async fn chunked_reply_arrives_in_pieces_of_at_most_the_chunk_size() {
    let server = start([Reply::Stream {
        status: StatusCode::OK,
        steps: vec![raw("event: delta\ndata: {}\n\n")],
        chunking: Some(Chunking {
            size: NonZeroUsize::new(7).unwrap(),
            delay: Duration::from_millis(5),
        }),
    }]);
    let mut response = post(&server).await;

    let mut chunks = Vec::new();
    while let Some(chunk) = response.chunk().await.unwrap() {
        chunks.push(chunk);
    }

    assert!(chunks.len() > 1);
    assert!(chunks.iter().all(|chunk| chunk.len() <= 7));
    assert_eq!(chunks.concat(), b"event: delta\ndata: {}\n\n");
}

#[tokio::test]
async fn disconnect_breaks_the_body_after_the_bytes_before_it() {
    let server = start([Reply::stream(vec![raw("event: delta\n"), Step::Disconnect])]);
    let mut response = post(&server).await;

    let first = response.chunk().await.unwrap();
    let rest = response.chunk().await;

    assert_eq!(first.as_deref(), Some(&b"event: delta\n"[..]));
    assert!(rest.is_err());
}
