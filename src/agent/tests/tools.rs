use std::sync::Arc;

use serde_json::json;
use tokio::sync::Notify;

use super::support::{
    Agent, answer, call, completed, describe, event, last_conversation, start, tool_call, user,
};
use crate::agent::Command;
use crate::agent::mock_provider::{Response, Step};
use crate::provider::{ConversationItem, ModelEvent, ProviderError};

#[tokio::test]
async fn the_answers_go_to_the_model_in_the_next_request_of_the_turn() {
    let mut agent = start(vec![
        Response::Streams(vec![
            tool_call("slow", "wait", json!(50)),
            tool_call("quick", "wait", json!(10)),
            completed(),
        ]),
        Response::Streams(vec![
            event(ModelEvent::TextChunk("Done".to_owned())),
            completed(),
        ]),
    ]);

    agent.send(Command::UserMessage("Hi".to_owned())).await;

    assert_eq!(
        agent.events_until_turn_ends().await,
        [
            "sent Hi",
            "slow started: wait 50",
            "quick started: wait 10",
            "usage 0",
            "quick finished: waited 10",
            "slow finished: waited 50",
            "text Done",
            "usage 0",
            "turn done",
        ]
    );
    assert_eq!(
        last_conversation(&agent),
        [
            user("Hi"),
            call("slow", "wait", json!(50)),
            call("quick", "wait", json!(10)),
            answer("slow", "waited 50"),
            answer("quick", "waited 10"),
        ]
    );
}

#[tokio::test]
async fn every_text_message_of_a_turn_is_completed_where_it_ends() {
    let mut agent = start(vec![
        Response::Streams(vec![
            event(ModelEvent::TextChunk("Let me look".to_owned())),
            event(ModelEvent::ItemCompleted(ConversationItem::Assistant {
                text: "Let me look".to_owned(),
            })),
            tool_call("a", "wait", json!(10)),
            completed(),
        ]),
        Response::Streams(vec![
            event(ModelEvent::TextChunk("Done".to_owned())),
            event(ModelEvent::ItemCompleted(ConversationItem::Assistant {
                text: "Done".to_owned(),
            })),
            completed(),
        ]),
    ]);

    agent.send(Command::UserMessage("Hi".to_owned())).await;

    assert_eq!(
        agent.events_until_turn_ends().await,
        [
            "sent Hi",
            "text Let me look",
            "text completed Let me look",
            "a started: wait 10",
            "usage 0",
            "a finished: waited 10",
            "text Done",
            "text completed Done",
            "usage 0",
            "turn done",
        ]
    );
}

#[tokio::test]
async fn a_turn_goes_on_as_long_as_the_model_calls_tools() {
    let mut agent = start(vec![
        Response::Streams(vec![tool_call("a", "wait", json!(10)), completed()]),
        Response::Streams(vec![tool_call("b", "fly", json!({})), completed()]),
        Response::Streams(vec![completed()]),
    ]);

    agent.send(Command::UserMessage("Hi".to_owned())).await;
    agent.events_until_turn_ends().await;

    assert_eq!(
        last_conversation(&agent),
        [
            user("Hi"),
            call("a", "wait", json!(10)),
            answer("a", "waited 10"),
            call("b", "fly", json!({})),
            answer("b", "unknown tool: fly"),
        ]
    );
}

#[tokio::test]
async fn a_tool_runs_while_the_response_still_streams() {
    let release = Arc::new(Notify::new());
    let mut agent = start(vec![
        Response::Streams(vec![
            tool_call("a", "wait", json!(10)),
            Step::Hold(Arc::clone(&release)),
            completed(),
        ]),
        Response::Streams(vec![completed()]),
    ]);

    agent.send(Command::UserMessage("Hi".to_owned())).await;

    assert_eq!(
        agent.next_lines(3).await,
        ["sent Hi", "a started: wait 10", "a finished: waited 10"]
    );
    release.notify_one();
    assert_eq!(
        agent.events_until_turn_ends().await,
        ["usage 0", "usage 0", "turn done"]
    );
}

#[tokio::test]
async fn a_message_sent_while_a_tool_runs_joins_after_the_answers() {
    let mut agent = start(vec![
        Response::Streams(vec![tool_call("a", "wait", json!(50)), completed()]),
        Response::Streams(vec![completed()]),
    ]);

    agent.send(Command::UserMessage("Hi".to_owned())).await;
    wait_for_the_tool_alone(&mut agent).await;
    agent.send(Command::UserMessage("Also".to_owned())).await;

    assert_eq!(
        agent.events_until_turn_ends().await,
        [
            "queued Also",
            "a finished: waited 50",
            "queue sent",
            "usage 0",
            "turn done",
        ]
    );
    assert_eq!(
        last_conversation(&agent),
        [
            user("Hi"),
            call("a", "wait", json!(50)),
            answer("a", "waited 50"),
            user("Also"),
        ]
    );
}

#[tokio::test]
async fn escape_while_a_tool_runs_cancels_the_turn_and_aborts_the_tool() {
    let mut agent = start(vec![
        Response::Streams(vec![tool_call("a", "wait", json!(50)), completed()]),
        Response::Streams(vec![completed()]),
    ]);

    agent.send(Command::UserMessage("Hi".to_owned())).await;
    wait_for_the_tool_alone(&mut agent).await;
    agent.send(Command::Cancel).await;
    assert_eq!(agent.events_until_turn_ends().await, ["turn cancelled"]);

    assert_next_message_follows_an_aborted_answer(&mut agent).await;
}

#[tokio::test]
async fn escape_with_a_queue_while_a_tool_runs_steers() {
    let mut agent = start(vec![
        Response::Streams(vec![tool_call("a", "wait", json!(50)), completed()]),
        Response::Streams(vec![completed()]),
    ]);

    agent.send(Command::UserMessage("Hi".to_owned())).await;
    wait_for_the_tool_alone(&mut agent).await;
    agent.send(Command::UserMessage("Next".to_owned())).await;
    agent.send(Command::Cancel).await;

    assert_eq!(
        agent.events_until_turn_ends().await,
        ["queued Next", "queue sent", "usage 0", "turn done"]
    );
    assert_eq!(last_conversation(&agent), after_an_aborted_answer());
}

#[tokio::test]
async fn a_provider_error_fails_the_turn_and_aborts_the_tool() {
    let mut agent = start(vec![
        Response::Streams(vec![
            tool_call("a", "wait", json!(50)),
            Step::Event(Err(ProviderError::Timeout)),
        ]),
        Response::Streams(vec![completed()]),
    ]);

    agent.send(Command::UserMessage("Hi".to_owned())).await;
    assert_eq!(
        agent.events_until_turn_ends().await,
        ["sent Hi", "a started: wait 50", "turn failed Timeout"]
    );

    assert_next_message_follows_an_aborted_answer(&mut agent).await;
}

#[tokio::test]
async fn dropping_the_command_sender_while_a_tool_runs_cancels_the_turn_and_ends_run() {
    let mut agent = start(vec![Response::Streams(vec![
        tool_call("a", "wait", json!(50)),
        completed(),
    ])]);

    agent.send(Command::UserMessage("Hi".to_owned())).await;
    wait_for_the_tool_alone(&mut agent).await;
    let mut events = agent.stop().await;

    assert_eq!(
        events.recv().await.map(|event| describe(&event)),
        Some("turn cancelled".to_owned())
    );
    assert!(events.recv().await.is_none());
}

/// The response to "Hi" is complete, and its only call, `a`, still runs.
async fn wait_for_the_tool_alone(agent: &mut Agent) {
    assert_eq!(
        agent.next_lines(3).await,
        ["sent Hi", "a started: wait 50", "usage 0"]
    );
}

async fn assert_next_message_follows_an_aborted_answer(agent: &mut Agent) {
    agent.send(Command::UserMessage("Next".to_owned())).await;
    agent.events_until_turn_ends().await;

    assert_eq!(last_conversation(agent), after_an_aborted_answer());
}

fn after_an_aborted_answer() -> [ConversationItem; 4] {
    [
        user("Hi"),
        call("a", "wait", json!(50)),
        answer("a", "aborted before the tool finished"),
        user("Next"),
    ]
}
