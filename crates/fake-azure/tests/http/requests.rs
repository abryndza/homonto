use crate::support::{post_body, post_with_key, raw, recorded_bodies, start, stream};

#[tokio::test]
async fn requests_are_recorded_in_order() {
    let server = start([stream(vec![raw("one")]), stream(vec![raw("two")])]);

    post_body(&server, r#"{"n":1}"#).await;
    post_body(&server, r#"{"n":2}"#).await;

    assert_eq!(recorded_bodies(&server), [r#"{"n":1}"#, r#"{"n":2}"#]);
}

#[tokio::test]
async fn unauthorized_request_is_not_recorded() {
    let server = start([]);

    post_with_key(&server, Some("wrong-key")).await;

    assert_eq!(recorded_bodies(&server), Vec::<String>::new());
}

#[tokio::test]
async fn request_after_the_last_reply_is_recorded() {
    let server = start([]);

    post_body(&server, r#"{"n":1}"#).await;

    assert_eq!(recorded_bodies(&server), [r#"{"n":1}"#]);
}
