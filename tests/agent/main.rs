mod support;

use std::time::Duration;

use harness::{
    agent::Event,
    provider::{ModelEvent, ProviderError},
};
use support::{
    FakeProvider, TestResult, answer, assistant, cancel, done, events_of_turn, next_event,
    reasoning, send, start_agent, usage, user,
};

#[tokio::test]
async fn user_message_streams_the_answer_and_ends_with_turn_done() -> TestResult {
    let provider = FakeProvider::answering(vec![answer(&["Hel", "lo"], "resp_1")]);
    let mut agent = start_agent(&provider);

    send(&agent, "Hi");

    assert_eq!(
        events_of_turn(&mut agent).await,
        vec![
            Event::TextChunk("Hel".to_owned()),
            Event::TextChunk("lo".to_owned()),
            Event::TurnDone { usage: usage() },
        ]
    );
    Ok(())
}

#[tokio::test]
async fn second_message_sends_the_earlier_items_and_continues_from_the_stored_response()
-> TestResult {
    let first = vec![
        ModelEvent::ItemCompleted(reasoning("secret")),
        ModelEvent::TextChunk("Hello".to_owned()),
        ModelEvent::ItemCompleted(assistant("Hello")),
        done("resp_1"),
    ];
    let provider = FakeProvider::answering(vec![first, answer(&["Fine"], "resp_2")]);
    let mut agent = start_agent(&provider);

    send(&agent, "Hi");
    events_of_turn(&mut agent).await;
    send(&agent, "How are you?");
    events_of_turn(&mut agent).await;

    let requests = provider.requests();
    let second = &requests[1];
    assert_eq!(
        second.items,
        vec![
            user("Hi"),
            reasoning("secret"),
            assistant("Hello"),
            user("How are you?"),
        ]
    );
    assert_eq!(second.stored_response_id.as_deref(), Some("resp_1"));
    assert_eq!(second.unstored_items, vec![user("How are you?")]);
    Ok(())
}

#[tokio::test]
async fn the_stored_response_moves_only_when_the_response_completes() -> TestResult {
    let provider =
        FakeProvider::stalling_first(vec![partial_answer(), answer(&["Fine"], "resp_2")]);
    let mut agent = start_agent(&provider);

    send(&agent, "Hi");
    next_event(&mut agent).await;
    cancel(&agent);
    events_of_turn(&mut agent).await;
    send(&agent, "Again");
    events_of_turn(&mut agent).await;

    let requests = provider.requests();
    assert_eq!(requests[1].stored_response_id, None);
    Ok(())
}

#[tokio::test]
async fn dropping_the_command_sender_ends_the_agent_task() -> TestResult {
    let provider = FakeProvider::answering(vec![]);
    let agent = start_agent(&provider);

    drop(agent.commands);

    tokio::time::timeout(Duration::from_secs(1), agent.task).await??;
    Ok(())
}

#[tokio::test]
async fn error_before_streaming_fails_the_turn_and_the_next_message_is_accepted() -> TestResult {
    let provider = FakeProvider::replying(vec![
        Err(ProviderError::RateLimited("slow down".to_owned())),
        Ok(answer(&["Fine"], "resp_1").into_iter().map(Ok).collect()),
    ]);
    let mut agent = start_agent(&provider);

    send(&agent, "Hi");
    let failed = events_of_turn(&mut agent).await;
    send(&agent, "Again");
    let next = events_of_turn(&mut agent).await;

    assert_eq!(
        failed,
        vec![Event::TurnFailed(ProviderError::RateLimited(
            "slow down".to_owned()
        ))]
    );
    assert_eq!(next.last(), Some(&Event::TurnDone { usage: usage() }));
    Ok(())
}

fn partial_answer() -> Vec<ModelEvent> {
    vec![ModelEvent::TextChunk("Hel".to_owned())]
}

#[tokio::test]
async fn cancel_mid_stream_ends_the_turn_with_turn_cancelled() -> TestResult {
    let provider = FakeProvider::stalling_first(vec![partial_answer()]);
    let mut agent = start_agent(&provider);

    send(&agent, "Hi");
    next_event(&mut agent).await;
    cancel(&agent);

    assert_eq!(next_event(&mut agent).await, Some(Event::TurnCancelled));
    provider.stalled_stream_dropped().await;
    Ok(())
}

#[tokio::test]
async fn error_in_the_stream_fails_the_turn_and_the_next_message_is_accepted() -> TestResult {
    let broken = vec![
        Ok(ModelEvent::TextChunk("Hel".to_owned())),
        Err(ProviderError::StreamClosed),
    ];
    let provider = FakeProvider::replying(vec![
        Ok(broken),
        Ok(answer(&["Fine"], "resp_1").into_iter().map(Ok).collect()),
    ]);
    let mut agent = start_agent(&provider);

    send(&agent, "Hi");
    let failed = events_of_turn(&mut agent).await;
    send(&agent, "Again");
    let next = events_of_turn(&mut agent).await;

    assert_eq!(
        failed,
        vec![
            Event::TextChunk("Hel".to_owned()),
            Event::TurnFailed(ProviderError::StreamClosed),
        ]
    );
    assert_eq!(next.last(), Some(&Event::TurnDone { usage: usage() }));
    Ok(())
}

#[tokio::test]
async fn failed_turn_leaves_no_partial_answer_and_keeps_the_cursor_of_the_last_response()
-> TestResult {
    let broken = vec![
        Ok(ModelEvent::ItemCompleted(reasoning("half"))),
        Ok(ModelEvent::ItemCompleted(assistant("Hel"))),
        Err(ProviderError::Timeout),
    ];
    let provider = FakeProvider::replying(vec![
        Ok(answer(&["Hello"], "resp_1").into_iter().map(Ok).collect()),
        Ok(broken),
        Ok(answer(&["Fine"], "resp_2").into_iter().map(Ok).collect()),
    ]);
    let mut agent = start_agent(&provider);

    send(&agent, "Hi");
    events_of_turn(&mut agent).await;
    send(&agent, "Again");
    events_of_turn(&mut agent).await;
    send(&agent, "Once more");
    events_of_turn(&mut agent).await;

    let requests = provider.requests();
    let third = &requests[2];
    assert_eq!(
        third.items,
        vec![
            user("Hi"),
            assistant("Hello"),
            user("Again"),
            user("Once more"),
        ]
    );
    assert_eq!(third.stored_response_id.as_deref(), Some("resp_1"));
    Ok(())
}

#[tokio::test]
async fn after_cancel_the_agent_accepts_a_message_and_does_not_send_the_partial_answer()
-> TestResult {
    let provider =
        FakeProvider::stalling_first(vec![partial_answer(), answer(&["Fine"], "resp_2")]);
    let mut agent = start_agent(&provider);

    send(&agent, "Hi");
    next_event(&mut agent).await;
    cancel(&agent);
    events_of_turn(&mut agent).await;
    send(&agent, "Again");
    events_of_turn(&mut agent).await;

    let requests = provider.requests();
    assert_eq!(requests[1].items, vec![user("Hi"), user("Again")]);
    Ok(())
}

#[tokio::test]
async fn user_message_during_a_turn_is_ignored() -> TestResult {
    let provider = FakeProvider::stalling_first(vec![partial_answer()]);
    let mut agent = start_agent(&provider);

    send(&agent, "Hi");
    next_event(&mut agent).await;
    send(&agent, "Ignored");
    cancel(&agent);
    events_of_turn(&mut agent).await;

    assert_eq!(provider.requests().len(), 1);
    Ok(())
}

#[tokio::test]
async fn dropping_the_command_sender_during_streaming_drops_the_stream_and_ends_the_task()
-> TestResult {
    let provider = FakeProvider::stalling_first(vec![partial_answer()]);
    let mut agent = start_agent(&provider);

    send(&agent, "Hi");
    next_event(&mut agent).await;
    drop(agent.commands);

    tokio::time::timeout(Duration::from_secs(1), agent.task).await??;
    provider.stalled_stream_dropped().await;
    Ok(())
}

#[tokio::test]
async fn cancel_after_a_completed_item_leaves_no_partial_items_in_the_conversation() -> TestResult {
    let provider = FakeProvider::stalling_first(vec![
        vec![
            ModelEvent::ItemCompleted(reasoning("half")),
            ModelEvent::TextChunk("Hel".to_owned()),
        ],
        answer(&["Fine"], "resp_2"),
    ]);
    let mut agent = start_agent(&provider);

    send(&agent, "Hi");
    next_event(&mut agent).await;
    cancel(&agent);
    events_of_turn(&mut agent).await;
    send(&agent, "Again");
    events_of_turn(&mut agent).await;

    assert_eq!(
        provider.requests()[1].items,
        vec![user("Hi"), user("Again")]
    );
    Ok(())
}

#[tokio::test]
async fn cancel_while_connecting_ends_the_turn_with_turn_cancelled() -> TestResult {
    let provider = FakeProvider::never_connecting();
    let mut agent = start_agent(&provider);

    send(&agent, "Hi");
    cancel(&agent);

    assert_eq!(next_event(&mut agent).await, Some(Event::TurnCancelled));
    Ok(())
}

#[tokio::test]
async fn dropping_the_command_sender_while_connecting_ends_the_task() -> TestResult {
    let provider = FakeProvider::never_connecting();
    let agent = start_agent(&provider);

    send(&agent, "Hi");
    drop(agent.commands);

    tokio::time::timeout(Duration::from_secs(1), agent.task).await??;
    Ok(())
}

#[tokio::test]
async fn stream_closing_without_done_fails_the_turn_and_leaves_no_partial_items() -> TestResult {
    let closed_early = vec![
        Ok(ModelEvent::TextChunk("Hel".to_owned())),
        Ok(ModelEvent::ItemCompleted(assistant("Hel"))),
    ];
    let provider = FakeProvider::replying(vec![
        Ok(closed_early),
        Ok(answer(&["Fine"], "resp_1").into_iter().map(Ok).collect()),
    ]);
    let mut agent = start_agent(&provider);

    send(&agent, "Hi");
    let failed = events_of_turn(&mut agent).await;
    send(&agent, "Again");
    events_of_turn(&mut agent).await;

    assert_eq!(
        failed,
        vec![
            Event::TextChunk("Hel".to_owned()),
            Event::TurnFailed(ProviderError::StreamClosed),
        ]
    );
    assert_eq!(
        provider.requests()[1].items,
        vec![user("Hi"), user("Again")]
    );
    Ok(())
}
