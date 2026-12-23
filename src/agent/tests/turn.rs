use super::support::{completed, event, start, usage};
use crate::agent::Command;
use crate::agent::agent_loop::{EFFORT, MODEL};
use crate::agent::mock_provider::{Response, Step};
use crate::provider::{ConversationItem, ModelEvent, ProviderError};

#[tokio::test]
async fn a_user_message_gets_the_answer_as_events() {
    let mut agent = start(vec![Response::Streams(vec![
        event(ModelEvent::ReasoningSummaryPartStarted),
        event(ModelEvent::ReasoningSummaryChunk("Thinking".to_owned())),
        event(ModelEvent::TextChunk("Hel".to_owned())),
        event(ModelEvent::TextChunk("lo".to_owned())),
        event(ModelEvent::ItemCompleted(ConversationItem::Assistant {
            text: "Hello".to_owned(),
        })),
        event(ModelEvent::Completed { usage: usage(7) }),
    ])]);

    agent.send(Command::UserMessage("Hi".to_owned())).await;
    let events = agent.events_until_turn_ends().await;

    assert_eq!(
        events,
        [
            "sent Hi",
            "reasoning part",
            "reasoning Thinking",
            "text Hel",
            "text lo",
            "text completed Hello",
            "usage 7",
            "turn done"
        ]
    );
    let conversations: Vec<_> = agent
        .requests()
        .into_iter()
        .map(|request| request.conversation)
        .collect();
    assert_eq!(
        conversations,
        [[ConversationItem::User {
            text: "Hi".to_owned()
        }]]
    );
}

#[tokio::test]
async fn a_provider_failing_before_the_stream_fails_the_turn() {
    let mut agent = start(vec![Response::Fails(ProviderError::Auth {
        message: "bad key".to_owned(),
    })]);

    agent.send(Command::UserMessage("Hi".to_owned())).await;

    assert_eq!(
        agent.events_until_turn_ends().await,
        ["sent Hi", r#"turn failed Auth { message: "bad key" }"#]
    );
}

#[tokio::test]
async fn a_provider_failing_mid_stream_fails_the_turn_after_the_chunks() {
    let mut agent = start(vec![Response::Streams(vec![
        event(ModelEvent::TextChunk("Hel".to_owned())),
        Step::Event(Err(ProviderError::Timeout)),
    ])]);

    agent.send(Command::UserMessage("Hi".to_owned())).await;

    assert_eq!(
        agent.events_until_turn_ends().await,
        ["sent Hi", "text Hel", "turn failed Timeout"]
    );
}

#[tokio::test]
async fn a_stream_ending_without_completed_fails_the_turn() {
    let mut agent = start(vec![Response::Streams(vec![event(ModelEvent::TextChunk(
        "Hel".to_owned(),
    ))])]);

    agent.send(Command::UserMessage("Hi".to_owned())).await;

    assert_eq!(
        agent.events_until_turn_ends().await,
        ["sent Hi", "text Hel", "turn failed StreamClosed"]
    );
}

#[tokio::test]
async fn every_request_uses_the_model_and_effort_of_the_agent_loop() {
    let mut agent = start(vec![Response::Streams(vec![completed()])]);

    agent.send(Command::UserMessage("Hi".to_owned())).await;
    agent.events_until_turn_ends().await;

    let models_and_efforts: Vec<_> = agent
        .requests()
        .into_iter()
        .map(|request| (request.model, request.effort))
        .collect();
    assert_eq!(models_and_efforts, [(MODEL.to_owned(), EFFORT)]);
}
