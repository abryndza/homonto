#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "test helpers fail the test by panicking"
)]

mod support;

use std::time::Duration;

use tokio_util::sync::CancellationToken;

use harness::{
    agent::{Event, TurnError, TurnOutcome},
    conversation::ResponseItem,
    provider::{ModelEvent, ProviderError, Usage},
};
use support::{
    FakeProvider, TestResult, WaitingTools, answer, assistant, calling, cancel, done,
    events_of_turn, file_with, new_agent, next_event, panic_call, read_call, reasoning, send,
    start_agent, start_agent_with_request_limit, start_agent_with_waiting_tools, tool_answer,
    tool_call, usage, user, wait_alone_call, wait_call,
};

#[tokio::test]
async fn user_message_streams_the_answer_and_ends_with_turn_done() -> TestResult {
    let provider = FakeProvider::answering(vec![answer(&["Hel", "lo"], "resp_1")]);
    let mut agent = start_agent(&provider);

    send(&mut agent, "Hi");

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

    send(&mut agent, "Hi");
    events_of_turn(&mut agent).await;
    send(&mut agent, "How are you?");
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

    send(&mut agent, "Hi");
    next_event(&mut agent).await;
    cancel(&mut agent);
    events_of_turn(&mut agent).await;
    send(&mut agent, "Again");
    events_of_turn(&mut agent).await;

    let requests = provider.requests();
    assert_eq!(requests[1].stored_response_id, None);
    Ok(())
}

#[tokio::test]
async fn error_before_streaming_fails_the_turn_and_the_next_message_is_accepted() -> TestResult {
    let provider = FakeProvider::replying(vec![
        Err(ProviderError::RateLimited("slow down".to_owned())),
        Ok(answer(&["Fine"], "resp_1").into_iter().map(Ok).collect()),
    ]);
    let mut agent = start_agent(&provider);

    send(&mut agent, "Hi");
    let failed = events_of_turn(&mut agent).await;
    send(&mut agent, "Again");
    let next = events_of_turn(&mut agent).await;

    assert_eq!(
        failed,
        vec![Event::TurnFailed(TurnError::Provider(
            ProviderError::RateLimited("slow down".to_owned())
        ))]
    );
    assert_eq!(next.last(), Some(&Event::TurnDone { usage: usage() }));
    Ok(())
}

#[tokio::test]
async fn read_call_runs_and_the_next_request_carries_the_call_and_its_answer() -> TestResult {
    let path = file_with("agent_numbered.txt", "hello\nworld\n");
    let provider = FakeProvider::answering(vec![
        calling(vec![read_call("call_1", &path)], "resp_1"),
        answer(&["It says hello"], "resp_2"),
    ]);
    let mut agent = start_agent(&provider);

    send(&mut agent, "What is in the file?");
    let events = events_of_turn(&mut agent).await;

    assert!(matches!(events.last(), Some(Event::TurnDone { .. })));
    let requests = provider.requests();
    let second = &requests[1];
    let answer = tool_answer("call_1", "1\thello\n2\tworld", false);
    assert_eq!(
        second.items,
        vec![
            user("What is in the file?"),
            read_call("call_1", &path),
            answer.clone()
        ]
    );
    assert_eq!(second.stored_response_id.as_deref(), Some("resp_1"));
    assert_eq!(second.unstored_items, vec![answer]);
    Ok(())
}

#[tokio::test]
async fn turn_done_carries_the_usage_summed_over_the_responses() -> TestResult {
    let path = file_with("agent_usage.txt", "text\n");
    let provider = FakeProvider::answering(vec![
        calling(vec![read_call("call_1", &path)], "resp_1"),
        answer(&["Done"], "resp_2"),
    ]);
    let mut agent = start_agent(&provider);

    send(&mut agent, "Read it");
    let events = events_of_turn(&mut agent).await;

    assert_eq!(
        events.last(),
        Some(&Event::TurnDone {
            usage: Usage {
                input_tokens: 20,
                output_tokens: 10,
                reasoning_tokens: 0
            }
        })
    );
    Ok(())
}

#[tokio::test]
async fn the_turn_ends_only_with_a_response_without_tool_calls() -> TestResult {
    let path = file_with("agent_two_reads.txt", "text\n");
    let provider = FakeProvider::answering(vec![
        calling(vec![read_call("call_1", &path)], "resp_1"),
        calling(vec![read_call("call_2", &path)], "resp_2"),
        answer(&["Done"], "resp_3"),
    ]);
    let mut agent = start_agent(&provider);

    send(&mut agent, "Read twice");
    let events = events_of_turn(&mut agent).await;

    assert_eq!(provider.requests().len(), 3);
    assert_eq!(
        events,
        vec![
            started("call_1", &format!("read {}", path.display())),
            finished_ok("call_1", "1\ttext"),
            started("call_2", &format!("read {}", path.display())),
            finished_ok("call_2", "1\ttext"),
            Event::TextChunk("Done".to_owned()),
            Event::TurnDone {
                usage: Usage {
                    input_tokens: 30,
                    output_tokens: 15,
                    reasoning_tokens: 0
                }
            }
        ]
    );
    Ok(())
}

#[tokio::test]
async fn reasoning_summary_events_reach_the_front_end_in_order_with_text_and_tool_events()
-> TestResult {
    let path = file_with("agent_reasoning_summary.txt", "text\n");
    let provider = FakeProvider::answering(vec![
        vec![
            ModelEvent::ReasoningPartStarted,
            ModelEvent::ReasoningPartFinished("**Plan**".to_owned()),
            ModelEvent::ItemCompleted(reasoning("enc_1")),
            ModelEvent::ItemCompleted(read_call("call_1", &path)),
            done("resp_1"),
        ],
        vec![
            ModelEvent::ReasoningPartStarted,
            ModelEvent::ReasoningPartFinished("**Check**".to_owned()),
            ModelEvent::TextChunk("Done".to_owned()),
            done("resp_2"),
        ],
    ]);
    let mut agent = start_agent(&provider);

    send(&mut agent, "Read it");

    assert_eq!(
        events_of_turn(&mut agent).await,
        vec![
            Event::ReasoningPartStarted,
            Event::ReasoningPartFinished("**Plan**".to_owned()),
            started("call_1", &format!("read {}", path.display())),
            finished_ok("call_1", "1\ttext"),
            Event::ReasoningPartStarted,
            Event::ReasoningPartFinished("**Check**".to_owned()),
            Event::TextChunk("Done".to_owned()),
            Event::TurnDone {
                usage: Usage {
                    input_tokens: 20,
                    output_tokens: 10,
                    reasoning_tokens: 0
                }
            },
        ]
    );
    Ok(())
}

#[tokio::test]
async fn answers_are_appended_in_the_order_of_the_calls() -> TestResult {
    let first = file_with("agent_order_1.txt", "one\n");
    let second = file_with("agent_order_2.txt", "two\n");
    let provider = FakeProvider::answering(vec![
        calling(
            vec![read_call("call_1", &first), read_call("call_2", &second)],
            "resp_1",
        ),
        answer(&["Fine"], "resp_2"),
    ]);
    let mut agent = start_agent(&provider);

    send(&mut agent, "Read both");
    events_of_turn(&mut agent).await;

    assert_eq!(
        provider.requests()[1].unstored_items,
        vec![
            tool_answer("call_1", "1\tone", false),
            tool_answer("call_2", "1\ttwo", false),
        ]
    );
    Ok(())
}

#[tokio::test]
async fn unknown_tool_gets_an_error_answer_and_the_turn_continues() -> TestResult {
    let provider = FakeProvider::answering(vec![
        calling(vec![tool_call("call_1", "grep", "{}")], "resp_1"),
        answer(&["Sorry"], "resp_2"),
    ]);
    let mut agent = start_agent(&provider);

    send(&mut agent, "Search");
    let events = events_of_turn(&mut agent).await;

    assert!(matches!(events.last(), Some(Event::TurnDone { .. })));
    assert_eq!(
        provider.requests()[1].unstored_items,
        vec![tool_answer("call_1", "unknown tool: grep", true)]
    );
    Ok(())
}

#[tokio::test]
async fn invalid_arguments_get_an_error_answer_and_the_turn_continues() -> TestResult {
    let provider = FakeProvider::answering(vec![
        calling(vec![tool_call("call_1", "read", "{}")], "resp_1"),
        answer(&["Sorry"], "resp_2"),
    ]);
    let mut agent = start_agent(&provider);

    send(&mut agent, "Read");
    let events = events_of_turn(&mut agent).await;

    assert!(matches!(events.last(), Some(Event::TurnDone { .. })));
    let [ResponseItem::ToolAnswer { text, is_error, .. }] =
        &provider.requests()[1].unstored_items[..]
    else {
        panic!("expected one tool answer");
    };
    assert!(*is_error);
    assert!(text.starts_with("invalid arguments: "), "{text}");
    Ok(())
}

#[tokio::test]
async fn failed_read_gets_an_error_answer_and_the_turn_continues() -> TestResult {
    let missing = file_with("agent_exists.txt", "").with_file_name("agent_missing.txt");
    let provider = FakeProvider::answering(vec![
        calling(vec![read_call("call_1", &missing)], "resp_1"),
        answer(&["No such file"], "resp_2"),
    ]);
    let mut agent = start_agent(&provider);

    send(&mut agent, "Read it");
    let events = events_of_turn(&mut agent).await;

    assert!(matches!(events.last(), Some(Event::TurnDone { .. })));
    let error = format!("file not found: {}", missing.display());
    assert_eq!(
        provider.requests()[1].unstored_items,
        vec![tool_answer("call_1", &error, true)]
    );
    Ok(())
}

#[tokio::test]
async fn failed_second_response_leaves_a_valid_conversation_for_the_next_message() -> TestResult {
    let path = file_with("agent_failed_second.txt", "text\n");
    let provider = FakeProvider::replying(vec![
        Ok(calling(vec![read_call("call_1", &path)], "resp_1")
            .into_iter()
            .map(Ok)
            .collect()),
        Err(ProviderError::RateLimited("slow down".to_owned())),
        Ok(answer(&["Fine"], "resp_2").into_iter().map(Ok).collect()),
    ]);
    let mut agent = start_agent(&provider);

    send(&mut agent, "Hi");
    let failed = events_of_turn(&mut agent).await;
    send(&mut agent, "Again");
    events_of_turn(&mut agent).await;

    assert!(matches!(failed.last(), Some(Event::TurnFailed(_))));
    let requests = provider.requests();
    let answer = tool_answer("call_1", "1\ttext", false);
    assert_eq!(
        requests[2].items,
        vec![
            user("Hi"),
            read_call("call_1", &path),
            answer.clone(),
            user("Again")
        ]
    );
    assert_eq!(requests[2].stored_response_id.as_deref(), Some("resp_1"));
    assert_eq!(requests[2].unstored_items, vec![answer, user("Again")]);
    Ok(())
}

fn partial_answer() -> Vec<ModelEvent> {
    vec![ModelEvent::TextChunk("Hel".to_owned())]
}

#[tokio::test]
async fn cancel_mid_stream_ends_the_turn_with_turn_cancelled() -> TestResult {
    let provider = FakeProvider::stalling_first(vec![partial_answer()]);
    let mut agent = start_agent(&provider);

    send(&mut agent, "Hi");
    next_event(&mut agent).await;
    cancel(&mut agent);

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

    send(&mut agent, "Hi");
    let failed = events_of_turn(&mut agent).await;
    send(&mut agent, "Again");
    let next = events_of_turn(&mut agent).await;

    assert_eq!(
        failed,
        vec![
            Event::TextChunk("Hel".to_owned()),
            Event::TurnFailed(TurnError::Provider(ProviderError::StreamClosed)),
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

    send(&mut agent, "Hi");
    events_of_turn(&mut agent).await;
    send(&mut agent, "Again");
    events_of_turn(&mut agent).await;
    send(&mut agent, "Once more");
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

    send(&mut agent, "Hi");
    next_event(&mut agent).await;
    cancel(&mut agent);
    events_of_turn(&mut agent).await;
    send(&mut agent, "Again");
    events_of_turn(&mut agent).await;

    let requests = provider.requests();
    assert_eq!(requests[1].items, vec![user("Hi"), user("Again")]);
    Ok(())
}

#[tokio::test]
async fn run_turn_answers_the_message_and_keeps_it_for_the_next_turn() -> TestResult {
    let provider = FakeProvider::answering(vec![
        answer(&["Hello"], "resp_1"),
        answer(&["Again"], "resp_2"),
    ]);
    let (mut agent, _events) = new_agent(&provider);

    let first = agent
        .run_turn("Hi".to_owned(), CancellationToken::new())
        .await;
    let second = agent
        .run_turn("More".to_owned(), CancellationToken::new())
        .await;

    assert_eq!((first, second), (TurnOutcome::Done, TurnOutcome::Done));
    assert_eq!(
        provider.requests()[1].items,
        vec![user("Hi"), assistant("Hello"), user("More")]
    );
    Ok(())
}

#[tokio::test]
async fn run_turn_with_a_cancelled_token_returns_cancelled() -> TestResult {
    let provider = FakeProvider::never_connecting();
    let (mut agent, mut events) = new_agent(&provider);
    let cancel = CancellationToken::new();
    cancel.cancel();

    let outcome = agent.run_turn("Hi".to_owned(), cancel).await;

    assert_eq!(outcome, TurnOutcome::Cancelled);
    assert_eq!(events.recv().await, Some(Event::TurnCancelled));
    Ok(())
}

#[tokio::test]
async fn dropping_a_running_turn_drops_the_stream() -> TestResult {
    let provider = FakeProvider::stalling_first(vec![partial_answer()]);
    let mut agent = start_agent(&provider);

    send(&mut agent, "Hi");
    next_event(&mut agent).await;
    agent.drop_turn();

    tokio::time::timeout(Duration::from_secs(1), provider.stalled_stream_dropped()).await?;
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

    send(&mut agent, "Hi");
    next_event(&mut agent).await;
    cancel(&mut agent);
    events_of_turn(&mut agent).await;
    send(&mut agent, "Again");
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

    send(&mut agent, "Hi");
    cancel(&mut agent);

    assert_eq!(next_event(&mut agent).await, Some(Event::TurnCancelled));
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

    send(&mut agent, "Hi");
    let failed = events_of_turn(&mut agent).await;
    send(&mut agent, "Again");
    events_of_turn(&mut agent).await;

    assert_eq!(
        failed,
        vec![
            Event::TextChunk("Hel".to_owned()),
            Event::TurnFailed(TurnError::Provider(ProviderError::StreamClosed)),
        ]
    );
    assert_eq!(
        provider.requests()[1].items,
        vec![user("Hi"), user("Again")]
    );
    Ok(())
}

#[tokio::test]
async fn a_tool_call_starts_when_its_item_is_completed_while_the_stream_is_open() -> TestResult {
    let mut tools = WaitingTools::new();
    let provider = FakeProvider::stalling_first(vec![vec![ModelEvent::ItemCompleted(wait_call(
        "call_1", "a",
    ))]]);
    let mut agent = start_agent_with_waiting_tools(&provider, &tools, 10);

    send(&mut agent, "Wait");

    assert_eq!(tools.next_started().await, "a");
    cancel(&mut agent);
    let events = events_of_turn(&mut agent).await;
    assert_eq!(events.last(), Some(&Event::TurnCancelled));
    Ok(())
}

#[tokio::test]
async fn answers_are_in_the_order_of_the_calls_when_the_second_call_finishes_first() -> TestResult {
    let mut tools = WaitingTools::new();
    let provider = FakeProvider::answering(vec![
        calling(
            vec![wait_call("call_1", "a"), wait_call("call_2", "b")],
            "resp_1",
        ),
        answer(&["Fine"], "resp_2"),
    ]);
    let mut agent = start_agent_with_waiting_tools(&provider, &tools, 10);

    send(&mut agent, "Wait twice");
    tools.next_started().await;
    tools.next_started().await;
    tools.release("b");
    tools.release("a");
    events_of_turn(&mut agent).await;

    assert_eq!(
        provider.requests()[1].unstored_items,
        vec![
            tool_answer("call_1", "a", false),
            tool_answer("call_2", "b", false),
        ]
    );
    Ok(())
}

#[tokio::test]
async fn no_more_tool_calls_run_at_once_than_the_limit() -> TestResult {
    let mut tools = WaitingTools::new();
    let provider = FakeProvider::answering(vec![
        calling(
            vec![
                wait_call("call_1", "a"),
                wait_call("call_2", "b"),
                wait_call("call_3", "c"),
            ],
            "resp_1",
        ),
        answer(&["Fine"], "resp_2"),
    ]);
    let mut agent = start_agent_with_waiting_tools(&provider, &tools, 2);

    send(&mut agent, "Wait three times");
    tools.next_started().await;
    tools.next_started().await;
    let third_started_early = tools.starts_another().await;
    tools.release("a");
    tools.release("b");
    tools.release("c");
    events_of_turn(&mut agent).await;

    assert!(!third_started_early);
    assert_eq!(tools.most_running_at_once(), 2);
    Ok(())
}

#[tokio::test]
async fn a_call_that_is_not_concurrency_safe_runs_alone_in_the_order_of_the_calls() -> TestResult {
    let mut tools = WaitingTools::new();
    let provider = FakeProvider::answering(vec![
        calling(
            vec![
                wait_call("call_1", "a"),
                wait_alone_call("call_2", "b"),
                wait_call("call_3", "c"),
            ],
            "resp_1",
        ),
        answer(&["Fine"], "resp_2"),
    ]);
    let mut agent = start_agent_with_waiting_tools(&provider, &tools, 10);

    send(&mut agent, "Wait three times");
    let first = tools.next_started().await;
    let second_started_early = tools.starts_another().await;
    tools.release("a");
    let second = tools.next_started().await;
    let third_started_early = tools.starts_another().await;
    tools.release("b");
    let third = tools.next_started().await;
    tools.release("c");
    events_of_turn(&mut agent).await;

    assert_eq!(
        (first.as_str(), second.as_str(), third.as_str()),
        ("a", "b", "c")
    );
    assert!(!second_started_early);
    assert!(!third_started_early);
    assert_eq!(tools.most_running_at_once(), 1);
    Ok(())
}

#[tokio::test]
async fn tool_finished_events_come_in_the_order_of_the_calls() -> TestResult {
    let mut tools = WaitingTools::new();
    let provider = FakeProvider::answering(vec![
        calling(
            vec![wait_call("call_1", "a"), wait_call("call_2", "b")],
            "resp_1",
        ),
        answer(&["Fine"], "resp_2"),
    ]);
    let mut agent = start_agent_with_waiting_tools(&provider, &tools, 10);

    send(&mut agent, "Wait twice");
    tools.next_started().await;
    tools.next_started().await;
    tools.release("b");
    tools.release("a");
    let events = events_of_turn(&mut agent).await;

    assert_eq!(
        events[..4],
        [
            started("call_1", "wait a"),
            started("call_2", "wait b"),
            finished_ok("call_1", "a"),
            finished_ok("call_2", "b"),
        ]
    );
    Ok(())
}

fn started(call_id: &str, description: &str) -> Event {
    Event::ToolStarted {
        call_id: call_id.to_owned(),
        description: description.to_owned(),
    }
}

fn finished_ok(call_id: &str, output: &str) -> Event {
    Event::ToolFinished {
        call_id: call_id.to_owned(),
        result: Ok(output.to_owned()),
    }
}

fn finished_err(call_id: &str, error: &str) -> Event {
    Event::ToolFinished {
        call_id: call_id.to_owned(),
        result: Err(error.to_owned()),
    }
}

#[tokio::test]
async fn a_failed_read_is_reported_as_started_and_finished_with_the_error() -> TestResult {
    let missing = file_with("agent_exists_2.txt", "").with_file_name("agent_missing_2.txt");
    let provider = FakeProvider::answering(vec![
        calling(vec![read_call("call_1", &missing)], "resp_1"),
        answer(&["No"], "resp_2"),
    ]);
    let mut agent = start_agent(&provider);

    send(&mut agent, "Read it");
    let events = events_of_turn(&mut agent).await;

    assert_eq!(
        events[..2],
        [
            started("call_1", &format!("read {}", missing.display())),
            finished_err("call_1", &format!("file not found: {}", missing.display())),
        ]
    );
    Ok(())
}

#[tokio::test]
async fn a_call_that_cannot_be_built_is_reported_with_the_tool_name_and_arguments() -> TestResult {
    let provider = FakeProvider::answering(vec![
        calling(
            vec![tool_call("call_1", "grep", "{\"pattern\":\"x\"}")],
            "resp_1",
        ),
        answer(&["Sorry"], "resp_2"),
    ]);
    let mut agent = start_agent(&provider);

    send(&mut agent, "Search");
    let events = events_of_turn(&mut agent).await;

    assert_eq!(
        events[..2],
        [
            started("call_1", "grep {\"pattern\":\"x\"}"),
            finished_err("call_1", "unknown tool: grep"),
        ]
    );
    Ok(())
}

#[tokio::test]
async fn arguments_in_the_description_of_a_call_that_cannot_be_built_are_shortened() -> TestResult {
    let long = "x".repeat(500);
    let provider = FakeProvider::answering(vec![
        calling(vec![tool_call("call_1", "grep", &long)], "resp_1"),
        answer(&["Sorry"], "resp_2"),
    ]);
    let mut agent = start_agent(&provider);

    send(&mut agent, "Search");
    let events = events_of_turn(&mut agent).await;

    let Some(Event::ToolStarted { description, .. }) = events.first() else {
        panic!("the first event is not a started event: {events:?}");
    };
    assert!(description.starts_with("grep xxx"));
    assert!(description.chars().count() < 120);
    Ok(())
}

fn aborted(call_id: &str) -> ResponseItem {
    tool_answer(call_id, "aborted: the call did not finish", true)
}

#[tokio::test]
async fn cancel_keeps_the_answer_of_a_call_that_finished_and_aborts_the_other() -> TestResult {
    let mut tools = WaitingTools::new();
    let provider = FakeProvider::answering(vec![
        calling(
            vec![wait_call("call_1", "a"), wait_call("call_2", "b")],
            "resp_1",
        ),
        answer(&["Fine"], "resp_2"),
    ]);
    let mut agent = start_agent_with_waiting_tools(&provider, &tools, 10);

    send(&mut agent, "Wait twice");
    tools.next_started().await;
    tools.next_started().await;
    tools.release("a");
    while next_event(&mut agent).await != Some(finished_ok("call_1", "a")) {}
    cancel(&mut agent);
    events_of_turn(&mut agent).await;
    send(&mut agent, "Again");
    events_of_turn(&mut agent).await;

    assert_eq!(
        provider.requests()[1].items,
        vec![
            user("Wait twice"),
            wait_call("call_1", "a"),
            wait_call("call_2", "b"),
            tool_answer("call_1", "a", false),
            aborted("call_2"),
            user("Again"),
        ]
    );
    Ok(())
}

#[tokio::test]
async fn cancel_while_the_model_streams_aborts_the_calls_started_so_far() -> TestResult {
    let mut tools = WaitingTools::new();
    let provider = FakeProvider::stalling_first(vec![
        vec![
            ModelEvent::ItemCompleted(reasoning("half")),
            ModelEvent::ItemCompleted(wait_call("call_1", "a")),
        ],
        answer(&["Fine"], "resp_2"),
    ]);
    let mut agent = start_agent_with_waiting_tools(&provider, &tools, 10);

    send(&mut agent, "Wait");
    tools.next_started().await;
    cancel(&mut agent);
    events_of_turn(&mut agent).await;
    send(&mut agent, "Again");
    events_of_turn(&mut agent).await;

    let second = &provider.requests()[1];
    assert_eq!(
        second.items,
        vec![
            user("Wait"),
            wait_call("call_1", "a"),
            aborted("call_1"),
            user("Again")
        ]
    );
    assert_eq!(second.stored_response_id, None);
    Ok(())
}

#[tokio::test]
async fn cancel_during_tool_work_gives_the_running_call_an_aborted_answer() -> TestResult {
    let mut tools = WaitingTools::new();
    let provider = FakeProvider::answering(vec![
        calling(vec![wait_call("call_1", "a")], "resp_1"),
        answer(&["Fine"], "resp_2"),
    ]);
    let mut agent = start_agent_with_waiting_tools(&provider, &tools, 10);

    send(&mut agent, "Wait");
    tools.next_started().await;
    cancel(&mut agent);
    let cancelled = events_of_turn(&mut agent).await;
    send(&mut agent, "Again");
    let next = events_of_turn(&mut agent).await;

    assert_eq!(cancelled.last(), Some(&Event::TurnCancelled));
    assert!(matches!(next.last(), Some(Event::TurnDone { .. })));
    let second = &provider.requests()[1];
    assert_eq!(
        second.items,
        vec![
            user("Wait"),
            wait_call("call_1", "a"),
            aborted("call_1"),
            user("Again")
        ]
    );
    assert!(
        second
            .unstored_items
            .ends_with(&[aborted("call_1"), user("Again")])
    );
    Ok(())
}

#[tokio::test]
async fn a_panic_in_a_tool_fails_the_turn_and_leaves_aborted_answers() -> TestResult {
    let tools = WaitingTools::new();
    let provider = FakeProvider::answering(vec![
        calling(
            vec![panic_call("call_1"), wait_call("call_2", "a")],
            "resp_1",
        ),
        answer(&["Fine"], "resp_2"),
    ]);
    let mut agent = start_agent_with_waiting_tools(&provider, &tools, 10);

    send(&mut agent, "Crash");
    let failed = events_of_turn(&mut agent).await;
    send(&mut agent, "Again");
    let next = events_of_turn(&mut agent).await;

    assert_eq!(
        failed.last(),
        Some(&Event::TurnFailed(TurnError::ToolPanicked))
    );
    assert!(matches!(next.last(), Some(Event::TurnDone { .. })));
    assert_eq!(
        provider.requests()[1].items,
        vec![
            user("Crash"),
            panic_call("call_1"),
            wait_call("call_2", "a"),
            aborted("call_1"),
            aborted("call_2"),
            user("Again"),
        ]
    );
    Ok(())
}

#[tokio::test]
async fn a_turn_stops_after_the_request_limit_and_the_next_turn_works() -> TestResult {
    let tools = WaitingTools::new();
    let provider = FakeProvider::answering(vec![
        calling(vec![wait_call("call_1", "a")], "resp_1"),
        calling(vec![wait_call("call_2", "b")], "resp_2"),
        answer(&["Fine"], "resp_3"),
    ]);
    tools.release("a");
    tools.release("b");
    let mut agent = start_agent_with_request_limit(&provider, &tools, 2);

    send(&mut agent, "Loop");
    let failed = events_of_turn(&mut agent).await;
    send(&mut agent, "Again");
    let next = events_of_turn(&mut agent).await;

    let Some(Event::TurnFailed(error)) = failed.last() else {
        panic!("the turn did not fail: {failed:?}");
    };
    assert_eq!(*error, TurnError::TooManyRequests { limit: 2 });
    let message = error.to_string();
    assert!(message.contains('2'), "{message}");
    assert!(message.contains("HARNESS_MAX_TURN_REQUESTS"), "{message}");
    assert!(matches!(next.last(), Some(Event::TurnDone { .. })));
    let requests = provider.requests();
    assert_eq!(requests.len(), 3);
    assert_eq!(
        requests[2].items,
        vec![
            user("Loop"),
            wait_call("call_1", "a"),
            tool_answer("call_1", "a", false),
            wait_call("call_2", "b"),
            tool_answer("call_2", "b", false),
            user("Again"),
        ]
    );
    Ok(())
}
