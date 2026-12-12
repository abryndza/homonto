use std::sync::Arc;

use tokio::sync::Notify;

use super::support::{completed, event, start, usage};
use crate::agent::Command;
use crate::agent::mock_provider::{Response, Step};
use crate::provider::{ConversationItem, ModelEvent, ProviderError};

#[tokio::test(start_paused = true)]
async fn a_message_sent_during_a_response_sends_no_event_and_the_response_goes_on() {
    let release = Arc::new(Notify::new());
    let mut agent = start(vec![
        Response::Streams(vec![
            event(ModelEvent::TextChunk("Hel".to_owned())),
            Step::Hold(Arc::clone(&release)),
            event(ModelEvent::TextChunk("lo".to_owned())),
            event(ModelEvent::Completed { usage: usage(7) }),
        ]),
        Response::Streams(vec![completed()]),
    ]);

    agent.send(Command::UserMessage("Hi".to_owned())).await;
    assert_eq!(agent.next_line().await, "text Hel");
    agent.send(Command::UserMessage("Also".to_owned())).await;
    agent.assert_no_event().await;
    release.notify_one();

    assert_eq!(agent.next_line().await, "text lo");
}

#[tokio::test(start_paused = true)]
async fn a_completed_response_with_a_queue_goes_on_with_the_queue_in_one_turn() {
    let release = Arc::new(Notify::new());
    let mut agent = start(vec![
        Response::Streams(vec![
            event(ModelEvent::TextChunk("Hel".to_owned())),
            Step::Hold(Arc::clone(&release)),
            event(ModelEvent::Completed { usage: usage(7) }),
        ]),
        Response::Streams(vec![
            event(ModelEvent::TextChunk("Sure".to_owned())),
            event(ModelEvent::Completed { usage: usage(3) }),
        ]),
    ]);

    agent.send(Command::UserMessage("Hi".to_owned())).await;
    assert_eq!(agent.next_line().await, "text Hel");
    agent.send(Command::UserMessage("Also".to_owned())).await;
    agent.assert_no_event().await;
    release.notify_one();

    assert_eq!(
        agent.next_lines(4).await,
        ["usage 7", r#"queued sent ["Also"]"#, "text Sure", "usage 3"]
    );
    assert_eq!(agent.next_line().await, "turn done");
    let mut events = agent.stop().await;
    assert!(events.recv().await.is_none());
}

#[tokio::test(start_paused = true)]
async fn two_queued_messages_reach_the_provider_as_separate_messages_in_one_request() {
    let release = Arc::new(Notify::new());
    let mut agent = start(vec![
        Response::Streams(vec![
            event(ModelEvent::TextChunk("Hel".to_owned())),
            Step::Hold(Arc::clone(&release)),
            completed(),
        ]),
        Response::Streams(vec![completed()]),
    ]);

    agent.send(Command::UserMessage("Hi".to_owned())).await;
    assert_eq!(agent.next_line().await, "text Hel");
    agent.send(Command::UserMessage("First".to_owned())).await;
    agent.send(Command::UserMessage("Second".to_owned())).await;
    agent.assert_no_event().await;
    release.notify_one();
    agent.events_until_turn_ends().await;

    let mut requests = agent.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(
        requests.remove(1).conversation,
        [
            ConversationItem::User {
                text: "Hi".to_owned()
            },
            ConversationItem::User {
                text: "First".to_owned()
            },
            ConversationItem::User {
                text: "Second".to_owned()
            },
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn escape_with_a_queue_steers_without_cancelling_the_turn() {
    let mut agent = start(vec![
        Response::Streams(vec![
            event(ModelEvent::TextChunk("Hel".to_owned())),
            Step::Hold(Arc::new(Notify::new())),
        ]),
        Response::Streams(vec![
            event(ModelEvent::TextChunk("Sure".to_owned())),
            event(ModelEvent::Completed { usage: usage(3) }),
        ]),
    ]);

    agent.send(Command::UserMessage("Hi".to_owned())).await;
    assert_eq!(agent.next_line().await, "text Hel");
    agent.send(Command::UserMessage("Instead".to_owned())).await;
    agent.assert_no_event().await;
    agent.send(Command::Cancel).await;

    assert_eq!(
        agent.next_lines(4).await,
        [
            r#"queued sent ["Instead"]"#,
            "text Sure",
            "usage 3",
            "turn done"
        ]
    );
    let mut events = agent.stop().await;
    assert!(events.recv().await.is_none());
}

#[tokio::test(start_paused = true)]
async fn a_provider_error_with_a_queue_reports_it_and_starts_a_new_turn_at_once() {
    let release = Arc::new(Notify::new());
    let mut agent = start(vec![
        Response::Streams(vec![
            event(ModelEvent::TextChunk("Hel".to_owned())),
            Step::Hold(Arc::clone(&release)),
            Step::Event(Err(ProviderError::Timeout)),
        ]),
        Response::Streams(vec![
            event(ModelEvent::TextChunk("Sure".to_owned())),
            event(ModelEvent::Completed { usage: usage(3) }),
        ]),
    ]);

    agent.send(Command::UserMessage("Hi".to_owned())).await;
    assert_eq!(agent.next_line().await, "text Hel");
    agent.send(Command::UserMessage("Also".to_owned())).await;
    agent.assert_no_event().await;
    release.notify_one();

    assert_eq!(
        agent.next_lines(5).await,
        [
            "turn failed Timeout",
            r#"queued sent ["Also"]"#,
            "text Sure",
            "usage 3",
            "turn done"
        ]
    );
}
