//! Helpers shared by the `ResponsesClient` tests.

use fake_responses_api::{API_KEY, FakeResponsesApi, Reply, Scenario};
use futures_util::StreamExt;
use homonto::api::ResponsesClient;
use homonto::api::{Endpoint, Provider};
use homonto::model::{Effort, Input, ModelEvent, ProviderError};
use homonto::provider::azure;
use homonto::tool::tools_factory;

pub(crate) const MODEL: &str = "gpt-5-mini";

pub(crate) fn start(replies: impl IntoIterator<Item = Reply>) -> FakeResponsesApi {
    FakeResponsesApi::start(Scenario::new(replies)).expect("the fake server did not start")
}

pub(crate) fn provider(server: &FakeResponsesApi) -> ResponsesClient {
    provider_with_key(server, API_KEY)
}

pub(crate) fn provider_with_key(server: &FakeResponsesApi, api_key: &str) -> ResponsesClient {
    let endpoint =
        azure::endpoint(server.url(), api_key.to_owned()).expect("the fake server has an http URL");
    client(endpoint)
}

pub(crate) fn client(endpoint: Endpoint) -> ResponsesClient {
    ResponsesClient::new(
        reqwest::Client::new(),
        endpoint,
        "Be brief.".to_owned(),
        tools_factory::specs(),
        &[],
    )
}

/// Pushes a user message and reads the whole stream: the events, then the error it ended
/// with, if any.
pub(crate) async fn answer(
    provider: &mut ResponsesClient,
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
