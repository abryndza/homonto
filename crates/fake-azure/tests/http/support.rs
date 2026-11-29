//! Requests to the fake server, as homonto sends them.

use fake_azure::{API_KEY, FakeAzure, Reply, Scenario, StatusCode, Step};

#[expect(
    clippy::expect_used,
    reason = "a failed setup fails the test; clippy counts only the root package's tests/ as tests"
)]
pub(crate) fn start(replies: impl IntoIterator<Item = Reply>) -> FakeAzure {
    FakeAzure::start(Scenario::new(replies)).expect("the fake server did not start")
}

pub(crate) async fn post(server: &FakeAzure) -> reqwest::Response {
    post_with_key(server, Some(API_KEY)).await
}

#[expect(
    clippy::expect_used,
    reason = "a failed setup fails the test; clippy counts only the root package's tests/ as tests"
)]
pub(crate) async fn post_with_key(server: &FakeAzure, api_key: Option<&str>) -> reqwest::Response {
    let mut request = reqwest::Client::new()
        .post(format!("{}/openai/v1/responses", server.url()))
        .body("{}");
    if let Some(api_key) = api_key {
        request = request.header("api-key", api_key);
    }
    request.send().await.expect("the request failed")
}

pub(crate) fn stream(steps: Vec<Step>) -> Reply {
    Reply::Stream {
        status: StatusCode::OK,
        steps,
        chunking: None,
    }
}

pub(crate) fn raw(text: &str) -> Step {
    Step::Raw(text.to_owned())
}
