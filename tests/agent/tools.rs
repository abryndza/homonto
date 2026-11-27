use crate::support::{FakeProvider, TestResult, answer, events_of_turn, send, start_agent};

#[tokio::test]
async fn every_request_offers_the_specs_of_the_built_in_tools() -> TestResult {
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
    assert_eq!(requests.len(), 2);
    for request in requests.iter() {
        assert_eq!(request.tool_names, ["read", "glob"]);
    }
    Ok(())
}
