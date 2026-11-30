//! Reads back the events of a built reply.

use serde_json::Value;

use crate::scenario::{Reply, Step};

/// The `data` of each event, checked against its `event:` line.
pub(crate) fn events(reply: Reply) -> Vec<Value> {
    let Reply::Stream { steps, .. } = reply else {
        panic!("the reply is not a stream");
    };
    steps.into_iter().map(event_data).collect()
}

/// `field` of every event of type `event_type`, in order.
pub(crate) fn field_of<'a>(events: &'a [Value], event_type: &str, field: &str) -> Vec<&'a Value> {
    events
        .iter()
        .filter(|event| event["type"] == event_type)
        .map(|event| &event[field])
        .collect()
}

fn event_data(step: Step) -> Value {
    let Step::Event {
        event: Some(event),
        data: Some(data),
    } = step
    else {
        panic!("not an event with a name and data: {step:?}");
    };
    let data: Value = serde_json::from_str(&data).unwrap();
    assert_eq!(data.get("type").unwrap(), event.as_str());
    data
}
