//! Short, valid streamed responses of the Responses API for tests, built from what the test
//! asks for instead of copied from a recording.
//!
//! Events carry only the fields a client parser reads; the full Azure shape stays in the
//! scenario files.

use serde_json::{Map, Value, json};

use crate::scenario::Step;

const RESPONSE_ID: &str = "resp_1";

const REASONING: &str = "reasoning";
const MESSAGE: &str = "message";
const FUNCTION_CALL: &str = "function_call";

/// The steps of one valid streamed response: `response.created`, the items in the order of
/// the calls, then `response.completed`. Ids count from 1 in each response.
#[derive(Debug)]
#[must_use]
pub struct ResponseSteps {
    steps: Vec<Step>,
    output: Vec<Value>,
}

impl ResponseSteps {
    pub fn new() -> Self {
        Self {
            steps: vec![
                Step::response_created(RESPONSE_ID),
                Step::response_in_progress(RESPONSE_ID),
            ],
            output: Vec::new(),
        }
    }

    /// One reasoning item with one summary part, one delta per piece. No pieces give a
    /// reasoning item without a summary.
    pub fn reasoning<'a>(mut self, pieces: impl IntoIterator<Item = &'a str>) -> Self {
        let id = format!("rs_{}", self.next_number(REASONING));
        let pieces: Vec<&str> = pieces.into_iter().collect();
        let text = (!pieces.is_empty()).then(|| pieces.concat());

        self.steps.push(item_event(
            "response.output_item.added",
            reasoning_item(&id, None),
        ));
        if let Some(text) = &text {
            self.steps.push(summary_event(
                "response.reasoning_summary_part.added",
                &id,
                [],
            ));
            self.steps.extend(pieces.iter().map(|piece| {
                summary_event(
                    "response.reasoning_summary_text.delta",
                    &id,
                    [("delta", (*piece).into())],
                )
            }));
            self.steps.push(summary_event(
                "response.reasoning_summary_text.done",
                &id,
                [("text", text.as_str().into())],
            ));
            self.steps.push(summary_event(
                "response.reasoning_summary_part.done",
                &id,
                [],
            ));
        }
        self.push_done(reasoning_item(&id, text.as_deref()))
    }

    /// One message item, one delta per piece.
    pub fn text<'a>(mut self, pieces: impl IntoIterator<Item = &'a str>) -> Self {
        let id = format!("msg_{}", self.next_number(MESSAGE));
        let pieces: Vec<&str> = pieces.into_iter().collect();

        self.steps.push(Step::message_added(&id));
        self.steps.push(Step::content_part_added(&id));
        self.steps
            .extend(pieces.iter().map(|piece| Step::text_delta(&id, piece)));
        self.steps
            .push(item_id_event("response.output_text.done", &id));
        self.steps
            .push(item_id_event("response.content_part.done", &id));
        self.push_done(message_item(&id, Some(&pieces.concat())))
    }

    /// One tool call whose arguments arrive in one delta.
    pub fn tool_call(mut self, name: &str, arguments: &str) -> Self {
        let number = self.next_number(FUNCTION_CALL);
        let (id, call_id) = (format!("fc_{number}"), format!("call_{number}"));

        let added = function_call_item(&id, &call_id, name, "");
        self.steps
            .push(item_event("response.output_item.added", added));
        self.steps.push(event(
            "response.function_call_arguments.delta",
            [("item_id", id.as_str().into()), ("delta", arguments.into())],
        ));
        self.steps
            .push(item_id_event("response.function_call_arguments.done", &id));
        self.push_done(function_call_item(&id, &call_id, name, arguments))
    }

    pub fn build(mut self) -> Vec<Step> {
        let response = json!({
            "id": RESPONSE_ID, "status": "completed", "output": self.output, "usage": USAGE.to_json(),
        });
        self.steps
            .push(event("response.completed", [("response", response)]));
        self.steps
    }

    /// The number of the next item of this `type`, counted from 1.
    fn next_number(&self, kind: &str) -> usize {
        self.output
            .iter()
            .filter(|item| item["type"] == kind)
            .count()
            + 1
    }

    fn push_done(mut self, item: Value) -> Self {
        self.steps
            .push(item_event("response.output_item.done", item.clone()));
        self.output.push(item);
        self
    }
}

impl Default for ResponseSteps {
    fn default() -> Self {
        Self::new()
    }
}

/// `None` is a reasoning item without a summary.
fn reasoning_item(id: &str, summary: Option<&str>) -> Value {
    let summary: Vec<Value> = summary
        .map(|text| json!({ "type": "summary_text", "text": text }))
        .into_iter()
        .collect();
    json!({ "type": REASONING, "id": id, "summary": summary, "encrypted_content": format!("encrypted_{id}") })
}

/// `None` is a message before its text has streamed.
fn message_item(id: &str, text: Option<&str>) -> Value {
    let content: Vec<Value> = text
        .map(|text| json!({ "type": "output_text", "text": text }))
        .into_iter()
        .collect();
    json!({ "type": MESSAGE, "id": id, "role": "assistant", "content": content })
}

fn function_call_item(id: &str, call_id: &str, name: &str, arguments: &str) -> Value {
    json!({ "type": FUNCTION_CALL, "id": id, "call_id": call_id, "name": name, "arguments": arguments })
}

/// The usage every response from [`ResponseSteps`] reports. The numbers differ, so a test
/// sees when two of them are swapped.
pub const USAGE: Usage = Usage {
    input_tokens: 11,
    cached_input_tokens: 3,
    output_tokens: 7,
    reasoning_tokens: 5,
    total_tokens: 18,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Usage {
    pub input_tokens: u64,
    pub cached_input_tokens: u64,
    pub output_tokens: u64,
    pub reasoning_tokens: u64,
    pub total_tokens: u64,
}

impl Usage {
    fn to_json(self) -> Value {
        json!({
            "input_tokens": self.input_tokens,
            "input_tokens_details": { "cached_tokens": self.cached_input_tokens },
            "output_tokens": self.output_tokens,
            "output_tokens_details": { "reasoning_tokens": self.reasoning_tokens },
            "total_tokens": self.total_tokens,
        })
    }
}

/// The steps a test needs to write a broken stream by hand, next to `Step::Wait` and
/// `Step::Disconnect`. [`ResponseSteps`] uses them too.
impl Step {
    pub fn response_created(response_id: &str) -> Self {
        event(
            "response.created",
            [("response", json!({ "id": response_id }))],
        )
    }

    pub fn response_in_progress(response_id: &str) -> Self {
        event(
            "response.in_progress",
            [("response", json!({ "id": response_id }))],
        )
    }

    /// The message item before its text has streamed.
    pub fn message_added(item_id: &str) -> Self {
        item_event("response.output_item.added", message_item(item_id, None))
    }

    pub fn content_part_added(item_id: &str) -> Self {
        item_id_event("response.content_part.added", item_id)
    }

    pub fn text_delta(item_id: &str, delta: &str) -> Self {
        event(
            "response.output_text.delta",
            [("item_id", item_id.into()), ("delta", delta.into())],
        )
    }
}

fn item_event(name: &str, item: Value) -> Step {
    event(name, [("item", item)])
}

fn item_id_event(name: &str, item_id: &str) -> Step {
    event(name, [("item_id", item_id.into())])
}

/// `summary_index` is always 0: a reasoning item from [`ResponseSteps`] has one summary part.
fn summary_event<const N: usize>(
    name: &str,
    item_id: &str,
    fields: [(&'static str, Value); N],
) -> Step {
    let summary = [("item_id", item_id.into()), ("summary_index", 0.into())];
    event(name, summary.into_iter().chain(fields))
}

/// An event whose `data` has `type` set to the event name, as in the recordings.
fn event(name: &str, fields: impl IntoIterator<Item = (&'static str, Value)>) -> Step {
    let mut data = Map::from_iter([("type".to_owned(), Value::from(name))]);
    data.extend(
        fields
            .into_iter()
            .map(|(field, value)| (field.to_owned(), value)),
    );
    Step::Event {
        event: Some(name.to_owned()),
        data: Some(Value::Object(data).to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reasoning_without_summary_has_no_summary_events_before_the_tool_call() {
        let steps = ResponseSteps::new()
            .reasoning([])
            .tool_call("read", r#"{"path":"src/main.rs"}"#)
            .build();

        // The order of transcript 4 in docs/api-transcripts.md.
        assert_eq!(
            event_types(&steps),
            [
                "response.created",
                "response.in_progress",
                "response.output_item.added",
                "response.output_item.done",
                "response.output_item.added",
                "response.function_call_arguments.delta",
                "response.function_call_arguments.done",
                "response.output_item.done",
                "response.completed",
            ]
        );
    }

    #[test]
    fn reasoning_summary_and_text_stream_inside_their_items() {
        let steps = ResponseSteps::new()
            .reasoning(["Liczę ", "17×23."])
            .text(["17 × 23", " = 391"])
            .build();

        // The order of transcript 1 in docs/api-transcripts.md.
        assert_eq!(
            event_types(&steps),
            [
                "response.created",
                "response.in_progress",
                "response.output_item.added",
                "response.reasoning_summary_part.added",
                "response.reasoning_summary_text.delta",
                "response.reasoning_summary_text.done",
                "response.reasoning_summary_part.done",
                "response.output_item.done",
                "response.output_item.added",
                "response.content_part.added",
                "response.output_text.delta",
                "response.output_text.done",
                "response.content_part.done",
                "response.output_item.done",
                "response.completed",
            ]
        );
    }

    #[test]
    fn each_tool_call_is_its_own_item_with_its_own_arguments() {
        let steps = ResponseSteps::new()
            .reasoning([])
            .tool_call("read", r#"{"path":"Cargo.toml"}"#)
            .tool_call("read", r#"{"path":"src/main.rs"}"#)
            .build();

        // The order of transcript 7 in docs/api-transcripts.md.
        assert_eq!(
            event_types(&steps),
            [
                "response.created",
                "response.in_progress",
                "response.output_item.added",
                "response.output_item.done",
                "response.output_item.added",
                "response.function_call_arguments.delta",
                "response.function_call_arguments.done",
                "response.output_item.done",
                "response.output_item.added",
                "response.function_call_arguments.delta",
                "response.function_call_arguments.done",
                "response.output_item.done",
                "response.completed",
            ]
        );
    }

    #[test]
    fn items_stream_one_after_another_in_the_order_of_the_calls() {
        let steps = ResponseSteps::new()
            .reasoning([])
            .text(["Sprawdzę plik."])
            .tool_call("read", r#"{"path":"src/main.rs"}"#)
            .build();

        // The order of transcript 8 in docs/api-transcripts.md.
        assert_eq!(
            event_types(&steps),
            [
                "response.created",
                "response.in_progress",
                "response.output_item.added",
                "response.output_item.done",
                "response.output_item.added",
                "response.content_part.added",
                "response.output_text.delta",
                "response.output_text.done",
                "response.content_part.done",
                "response.output_item.done",
                "response.output_item.added",
                "response.function_call_arguments.delta",
                "response.function_call_arguments.done",
                "response.output_item.done",
                "response.completed",
            ]
        );
    }

    #[test]
    fn completed_response_lists_the_items_with_ids_counted_from_one() {
        let steps = ResponseSteps::new()
            .text(["17 × 23", " = 391"])
            .tool_call("read", "{}")
            .tool_call("list", "{}")
            .build();

        let completed = last_data(&steps);
        assert_eq!(completed.pointer("/response/id"), Some(&json!("resp_1")));
        assert_eq!(
            completed.pointer("/response/output"),
            Some(&json!([
                { "type": "message", "id": "msg_1", "role": "assistant",
                  "content": [{ "type": "output_text", "text": "17 × 23 = 391" }] },
                { "type": "function_call", "id": "fc_1", "call_id": "call_1", "name": "read", "arguments": "{}" },
                { "type": "function_call", "id": "fc_2", "call_id": "call_2", "name": "list", "arguments": "{}" },
            ]))
        );
    }

    fn last_data(steps: &[Step]) -> Value {
        let Some(Step::Event {
            data: Some(data), ..
        }) = steps.last()
        else {
            panic!("the last step is not an event with data: {steps:?}");
        };
        serde_json::from_str(data).unwrap()
    }

    /// The `event:` names of the steps, with runs of the same name collapsed into one.
    fn event_types(steps: &[Step]) -> Vec<&str> {
        let mut types: Vec<&str> = steps
            .iter()
            .filter_map(|step| {
                if let Step::Event { event, .. } = step {
                    event.as_deref()
                } else {
                    None
                }
            })
            .collect();
        types.dedup();
        types
    }
}
