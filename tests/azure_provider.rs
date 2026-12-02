//! `AzureProvider` against fake-azure: what the server answers goes in, the events of the
//! stream come out.

use fake_azure::{API_KEY, FakeAzure, Reply, ResponseSteps, Scenario, StatusCode, Step};
use futures_util::StreamExt;
use homonto::provider::{
    AzureConfig, AzureProvider, ConversationItem, Effort, Input, ModelEvent, Provider,
    ProviderError, Usage,
};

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

    let (events, error) = answer(&mut provider).await;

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
async fn answer(provider: &mut AzureProvider) -> (Vec<ModelEvent>, Option<ProviderError>) {
    provider.push(Input::UserMessage("Hi".to_owned()));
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

/// `fake_azure::USAGE` as the provider reports it.
fn usage() -> Usage {
    Usage {
        input_tokens: fake_azure::USAGE.input_tokens,
        cached_input_tokens: fake_azure::USAGE.cached_input_tokens,
        output_tokens: fake_azure::USAGE.output_tokens,
        reasoning_tokens: fake_azure::USAGE.reasoning_tokens,
    }
}
