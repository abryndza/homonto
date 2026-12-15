use serde_json::json;

use super::support::{
    Agent, answer, call, completed, event, last_conversation, start, tool_call, user,
};
use crate::agent::mock_provider::Response;
use crate::agent::{Answer, Command};
use crate::provider::ModelEvent;
use crate::tool::ToolError;

#[tokio::test]
async fn the_turn_goes_on_after_an_approval() {
    let mut agent = start(vec![asks(), says("Done")]);

    agent.send(Command::UserMessage("Hi".to_owned())).await;
    wait_until_the_call_waits_for_permission(&mut agent).await;
    answer_question(&mut agent, Answer::Approved).await;

    assert_eq!(
        agent.events_until_turn_ends().await,
        ["a finished: waited 10", "text Done", "usage 0", "turn done",]
    );
}

#[tokio::test]
async fn a_refusal_ends_the_turn() {
    let mut agent = start(vec![asks()]);

    agent.send(Command::UserMessage("Hi".to_owned())).await;
    wait_until_the_call_waits_for_permission(&mut agent).await;
    answer_question(&mut agent, Answer::Refused).await;

    assert_eq!(
        agent.events_until_turn_ends().await,
        [refused_a(), "turn cancelled".to_owned()]
    );
}

#[tokio::test]
async fn a_refusal_with_a_queue_sends_the_queue() {
    let mut agent = start(vec![asks(), says("Sure")]);

    agent.send(Command::UserMessage("Hi".to_owned())).await;
    wait_until_the_call_waits_for_permission(&mut agent).await;
    agent.send(Command::UserMessage("Instead".to_owned())).await;
    assert_eq!(agent.next_line().await, "queued Instead");
    answer_question(&mut agent, Answer::Refused).await;

    assert_eq!(
        agent.events_until_turn_ends().await,
        [
            &refused_a(),
            "queue sent",
            "text Sure",
            "usage 0",
            "turn done",
        ]
    );
}

#[tokio::test]
async fn the_model_hears_of_a_refusal_with_the_next_message() {
    let mut agent = start(vec![asks(), says("Sure")]);

    agent.send(Command::UserMessage("Hi".to_owned())).await;
    wait_until_the_call_waits_for_permission(&mut agent).await;
    answer_question(&mut agent, Answer::Refused).await;
    agent.events_until_turn_ends().await;
    agent.send(Command::UserMessage("Instead".to_owned())).await;
    agent.events_until_turn_ends().await;

    assert_eq!(
        last_conversation(&agent),
        [
            user("Hi"),
            call("a", "ask", json!(10)),
            answer("a", &ToolError::Refused.to_string()),
            user("Instead"),
        ]
    );
}

/// A response whose only call, `a`, needs the user's permission.
fn asks() -> Response {
    Response::Streams(vec![tool_call("a", "ask", json!(10)), completed()])
}

fn says(text: &str) -> Response {
    Response::Streams(vec![
        event(ModelEvent::TextChunk(text.to_owned())),
        completed(),
    ])
}

/// The response is complete, and only the call still waits for its answer.
async fn wait_until_the_call_waits_for_permission(agent: &mut Agent) {
    assert_eq!(
        agent.next_lines(3).await,
        ["sent Hi", "a started: wait 10", "usage 0"]
    );
}

async fn answer_question(agent: &mut Agent, answer: Answer) {
    let reply = agent.next_question().await;
    reply.send(answer).expect("nobody waits for the answer");
}

fn refused_a() -> String {
    format!("a failed: {}", ToolError::Refused)
}
