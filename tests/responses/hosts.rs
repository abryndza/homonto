//! `ResponsesClient` against fake-responses-api through the endpoint of each provider other
//! than Azure, which the other tests use: the request reaches the host's path with the key
//! where that host expects it.

use crate::support::{answer, client, start};
use fake_responses_api::{API_KEY, FakeResponsesApi, Reply, ResponseSteps};
use homonto::api::Endpoint;
use homonto::model::{ConversationItem, ModelEvent, ProviderError};
use homonto::provider::openai;

#[tokio::test]
async fn openai_takes_the_key_as_a_bearer_token() {
    let server = start([Reply::stream(ResponseSteps::new().text(["Hello"]).build())]);
    let mut client = client(openai_endpoint(&server, API_KEY));

    let (events, error) = answer(&mut client, "Hi").await;

    assert!(error.is_none(), "{error:?}");
    assert!(
        events.contains(&ModelEvent::ItemCompleted(ConversationItem::Assistant {
            text: "Hello".to_owned()
        })),
        "{events:?}"
    );
}

#[tokio::test]
async fn openai_with_a_wrong_key_is_an_auth_error() {
    let server = start([]);
    let mut client = client(openai_endpoint(&server, "wrong-key"));

    let (_, error) = answer(&mut client, "Hi").await;

    assert!(
        matches!(error, Some(ProviderError::Auth { .. })),
        "{error:?}"
    );
}

/// The fake serves OpenAI's API under `/v1`, as `https://api.openai.com/v1` does.
fn openai_endpoint(server: &FakeResponsesApi, api_key: &str) -> Endpoint {
    openai::endpoint(&format!("{}/v1", server.url()), api_key.to_owned())
        .expect("the fake server has an http URL")
}
