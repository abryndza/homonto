use super::support::start;
use crate::agent::Command;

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
