use harness::provider::ModelEvent;

use crate::support::{
    FakeProvider, TestResult, answer, assistant, cancel, cursor, events_of_turn, next_event, send,
    start_agent, user,
};

#[tokio::test]
async fn first_request_carries_no_cursor_and_the_next_one_the_cursor_from_done() -> TestResult {
    let provider = FakeProvider::answering(vec![
        answer(&["Hello"], "resp_1"),
        answer(&["Fine"], "resp_2"),
    ]);
    let mut agent = start_agent(&provider);

    send(&mut agent, "Hi");
    events_of_turn(&mut agent).await;
    send(&mut agent, "How are you?");
    events_of_turn(&mut agent).await;

    let requests = provider.requests();
    let [first, second] = requests.as_slice() else {
        panic!("expected two requests, got {}", requests.len());
    };
    assert_eq!(first.cursor, None);
    assert_eq!(second.cursor, Some(cursor("resp_1")));
    Ok(())
}

#[tokio::test]
async fn after_a_cancelled_response_the_next_request_carries_the_cursor_of_the_last_completed_one()
-> TestResult {
    let partial = vec![ModelEvent::TextChunk("Hel".to_owned())];
    let provider = FakeProvider::stalling_second(vec![
        answer(&["Hello"], "resp_1"),
        partial,
        answer(&["Fine"], "resp_3"),
    ]);
    let mut agent = start_agent(&provider);

    send(&mut agent, "Hi");
    events_of_turn(&mut agent).await;
    send(&mut agent, "Again");
    next_event(&mut agent).await;
    cancel(&mut agent);
    events_of_turn(&mut agent).await;
    send(&mut agent, "Once more");
    events_of_turn(&mut agent).await;

    let third = &provider.requests()[2];
    assert_eq!(third.cursor, Some(cursor("resp_1")));
    assert_eq!(
        third.items,
        [
            user("Hi"),
            assistant("Hello"),
            user("Again"),
            user("Once more")
        ]
    );
    Ok(())
}
