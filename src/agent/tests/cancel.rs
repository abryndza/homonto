use std::sync::Arc;

use tokio::sync::Notify;

use super::support::{completed, describe, event, start, usage};
use crate::agent::Command;
use crate::agent::mock_provider::{Response, Step};
use crate::provider::{ConversationItem, ModelEvent};

#[tokio::test]
async fn escape_between_turns_sends_no_event() {
    let agent = start(vec![]);

    agent.send(Command::Cancel).await;
    let mut events = agent.stop().await;

    assert!(events.recv().await.is_none());
}

#[tokio::test]
async fn dropping_the_command_sender_ends_run() {
    let agent = start(vec![]);

    agent.stop().await;
}

#[tokio::test]
async fn escape_during_a_response_with_an_empty_queue_cancels_the_turn() {
    let release = Arc::new(Notify::new());
    let mut agent = start(vec![Response::Streams(vec![
        event(ModelEvent::TextChunk("Hel".to_owned())),
        Step::Hold(Arc::clone(&release)),
        event(ModelEvent::TextChunk("lo".to_owned())),
        event(ModelEvent::Completed { usage: usage(7) }),
    ])]);

    agent.send(Command::UserMessage("Hi".to_owned())).await;
    assert_eq!(agent.next_line().await, "text Hel");
    agent.send(Command::Cancel).await;
    assert_eq!(agent.events_until_turn_ends().await, ["turn cancelled"]);
    // A dropped stream cannot be released: the rest of the response never arrives.
    release.notify_one();
    let mut events = agent.stop().await;

    assert!(events.recv().await.is_none());
}

#[tokio::test]
async fn escape_before_the_first_event_cancels_the_turn() {
    let release = Arc::new(Notify::new());
    let mut agent = start(vec![Response::Streams(vec![
        Step::Hold(Arc::clone(&release)),
        event(ModelEvent::TextChunk("Hel".to_owned())),
        event(ModelEvent::Completed { usage: usage(7) }),
    ])]);

    agent.send(Command::UserMessage("Hi".to_owned())).await;
    agent.send(Command::Cancel).await;

    assert_eq!(agent.events_until_turn_ends().await, ["turn cancelled"]);
}

#[tokio::test]
async fn escape_while_the_provider_is_still_connecting_cancels_the_turn() {
    let mut agent = start(vec![Response::Connecting]);

    agent.send(Command::UserMessage("Hi".to_owned())).await;
    agent.send(Command::Cancel).await;

    assert_eq!(agent.events_until_turn_ends().await, ["turn cancelled"]);
}

#[tokio::test]
async fn items_completed_before_escape_stay_in_the_conversation() {
    let release = Arc::new(Notify::new());
    let mut agent = start(vec![
        Response::Streams(vec![
            event(ModelEvent::ItemCompleted(ConversationItem::Assistant {
                text: "Hel".to_owned(),
            })),
            event(ModelEvent::TextChunk("Hel".to_owned())),
            Step::Hold(release),
        ]),
        Response::Streams(vec![completed()]),
    ]);

    agent.send(Command::UserMessage("Hi".to_owned())).await;
    assert_eq!(agent.next_line().await, "text Hel");
    agent.send(Command::Cancel).await;
    agent.events_until_turn_ends().await;
    agent.send(Command::UserMessage("Next".to_owned())).await;
    agent.events_until_turn_ends().await;

    let second_request = agent.requests().remove(1);
    assert!(
        second_request.conversation.starts_with(&[
            user("Hi"),
            ConversationItem::Assistant {
                text: "Hel".to_owned()
            },
        ]),
        "{:?}",
        second_request.conversation
    );
}

#[tokio::test]
async fn the_message_after_escape_reaches_the_model_after_a_note_about_the_cancel() {
    let release = Arc::new(Notify::new());
    let mut agent = start(vec![
        Response::Streams(vec![
            event(ModelEvent::TextChunk("Hel".to_owned())),
            Step::Hold(release),
        ]),
        Response::Streams(vec![completed()]),
    ]);
    agent.send(Command::UserMessage("Hi".to_owned())).await;
    assert_eq!(agent.next_line().await, "text Hel");
    agent.send(Command::Cancel).await;
    agent.events_until_turn_ends().await;

    agent.send(Command::UserMessage("Next".to_owned())).await;
    agent.events_until_turn_ends().await;

    let second_request = agent.requests().remove(1);
    assert_eq!(
        second_request.conversation,
        [
            user("Hi"),
            user("The user interrupted the previous turn on purpose."),
            user("Next"),
        ]
    );
}

#[tokio::test]
async fn dropping_the_command_sender_during_a_turn_cancels_it_and_ends_run() {
    let release = Arc::new(Notify::new());
    let mut agent = start(vec![Response::Streams(vec![
        event(ModelEvent::TextChunk("Hel".to_owned())),
        Step::Hold(release),
    ])]);

    agent.send(Command::UserMessage("Hi".to_owned())).await;
    assert_eq!(agent.next_line().await, "text Hel");
    let mut events = agent.stop().await;

    assert_eq!(
        events.recv().await.map(|event| describe(&event)),
        Some("turn cancelled".to_owned())
    );
    assert!(events.recv().await.is_none());
}

#[tokio::test]
async fn dropping_the_command_sender_with_a_queue_cancels_the_turn_without_sending_the_queue() {
    let release = Arc::new(Notify::new());
    let mut agent = start(vec![
        Response::Streams(vec![
            event(ModelEvent::TextChunk("Hel".to_owned())),
            Step::Hold(release),
        ]),
        Response::Streams(vec![completed()]),
    ]);

    agent.send(Command::UserMessage("Hi".to_owned())).await;
    assert_eq!(agent.next_line().await, "text Hel");
    agent.send(Command::UserMessage("Also".to_owned())).await;
    let mut events = agent.stop().await;

    assert_eq!(
        events.recv().await.map(|event| describe(&event)),
        Some("turn cancelled".to_owned())
    );
    assert!(events.recv().await.is_none());
}

fn user(text: &str) -> ConversationItem {
    ConversationItem::User {
        text: text.to_owned(),
    }
}
