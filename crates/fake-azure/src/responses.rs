//! Short, valid streamed responses of the Responses API for tests, built from what the test
//! asks for instead of copied from a recording.
//!
//! Events carry only the fields a client parser reads; the full Azure shape stays in the
//! scenario files.

use serde_json::{Map, Value, json};

use crate::scenario::Step;

const RESPONSE_ID: &str = "resp_1";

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
        let id = format!("rs_{}", self.next_number("reasoning"));
        let pieces: Vec<&str> = pieces.into_iter().collect();
        let text = pieces.concat();
        let summary = if pieces.is_empty() {
            vec![]
        } else {
            vec![text.as_str()]
        };

        self.steps.push(Step::reasoning_added(&id));
        if !pieces.is_empty() {
            self.steps.push(Step::summary_part_added(&id));
            self.steps.extend(
                pieces
                    .iter()
                    .map(|piece| Step::summary_text_delta(&id, piece)),
            );
            self.steps.push(Step::summary_text_done(&id, &text));
            self.steps.push(Step::summary_part_done(&id));
        }
        self.push_done(reasoning_item(&id, &summary))
    }

    /// One message item, one delta per piece.
    pub fn text<'a>(mut self, pieces: impl IntoIterator<Item = &'a str>) -> Self {
        let id = format!("msg_{}", self.next_number("message"));
        let pieces: Vec<&str> = pieces.into_iter().collect();

        self.steps.push(Step::message_added(&id));
        self.steps.push(Step::content_part_added(&id));
        self.steps
            .extend(pieces.iter().map(|piece| Step::text_delta(&id, piece)));
        self.steps.push(Step::text_done(&id));
        self.steps.push(Step::content_part_done(&id));
        self.push_done(message_item(&id, Some(&pieces.concat())))
    }

    /// One tool call whose arguments arrive in one delta.
    pub fn tool_call(mut self, name: &str, arguments: &str) -> Self {
        let number = self.next_number("function_call");
        let (id, call_id) = (format!("fc_{number}"), format!("call_{number}"));

        self.steps
            .push(Step::function_call_added(&id, &call_id, name));
        self.steps.push(Step::arguments_delta(&id, arguments));
        self.steps.push(Step::arguments_done(&id));
        self.push_done(function_call_item(&id, &call_id, name, arguments))
    }

    pub fn build(mut self) -> Vec<Step> {
        self.steps
            .push(Step::response_completed(RESPONSE_ID, &self.output));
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
            .push(item_event("response.output_item.done", &item));
        self.output.push(item);
        self
    }
}

impl Default for ResponseSteps {
    fn default() -> Self {
        Self::new()
    }
}

fn reasoning_item(id: &str, summary: &[&str]) -> Value {
    let summary: Vec<Value> = summary
        .iter()
        .map(|text| json!({ "type": "summary_text", "text": text }))
        .collect();
    json!({ "type": "reasoning", "id": id, "summary": summary, "encrypted_content": format!("encrypted_{id}") })
}

/// `None` is a message before its text has streamed.
fn message_item(id: &str, text: Option<&str>) -> Value {
    let content: Vec<Value> = text
        .map(|text| json!({ "type": "output_text", "text": text }))
        .into_iter()
        .collect();
    json!({ "type": "message", "id": id, "role": "assistant", "content": content })
}

fn function_call_item(id: &str, call_id: &str, name: &str, arguments: &str) -> Value {
    json!({ "type": "function_call", "id": id, "call_id": call_id, "name": name, "arguments": arguments })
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

/// One constructor per event type [`ResponseSteps`] emits, so a test can also write a
/// broken stream by hand. The `*_added` steps carry the item before its content has
/// streamed; the `*_done` steps carry it whole.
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

    pub fn reasoning_added(item_id: &str) -> Self {
        item_event("response.output_item.added", &reasoning_item(item_id, &[]))
    }

    pub fn message_added(item_id: &str) -> Self {
        item_event("response.output_item.added", &message_item(item_id, None))
    }

    pub fn function_call_added(item_id: &str, call_id: &str, name: &str) -> Self {
        let item = function_call_item(item_id, call_id, name, "");
        item_event("response.output_item.added", &item)
    }

    /// `summary` holds the one summary part, or nothing.
    pub fn reasoning_done(item_id: &str, summary: &[&str]) -> Self {
        item_event(
            "response.output_item.done",
            &reasoning_item(item_id, summary),
        )
    }

    pub fn message_done(item_id: &str, text: &str) -> Self {
        item_event(
            "response.output_item.done",
            &message_item(item_id, Some(text)),
        )
    }

    pub fn function_call_done(item_id: &str, call_id: &str, name: &str, arguments: &str) -> Self {
        let item = function_call_item(item_id, call_id, name, arguments);
        item_event("response.output_item.done", &item)
    }

    /// `summary_index` is always 0: a reasoning item from [`ResponseSteps`] has one summary
    /// part.
    pub fn summary_part_added(item_id: &str) -> Self {
        event(
            "response.reasoning_summary_part.added",
            [("item_id", item_id.into()), ("summary_index", 0.into())],
        )
    }

    pub fn summary_text_delta(item_id: &str, delta: &str) -> Self {
        event(
            "response.reasoning_summary_text.delta",
            [
                ("item_id", item_id.into()),
                ("summary_index", 0.into()),
                ("delta", delta.into()),
            ],
        )
    }

    pub fn summary_text_done(item_id: &str, text: &str) -> Self {
        event(
            "response.reasoning_summary_text.done",
            [
                ("item_id", item_id.into()),
                ("summary_index", 0.into()),
                ("text", text.into()),
            ],
        )
    }

    pub fn summary_part_done(item_id: &str) -> Self {
        event(
            "response.reasoning_summary_part.done",
            [("item_id", item_id.into()), ("summary_index", 0.into())],
        )
    }

    pub fn content_part_added(item_id: &str) -> Self {
        event("response.content_part.added", [("item_id", item_id.into())])
    }

    pub fn text_delta(item_id: &str, delta: &str) -> Self {
        event(
            "response.output_text.delta",
            [("item_id", item_id.into()), ("delta", delta.into())],
        )
    }

    pub fn text_done(item_id: &str) -> Self {
        event("response.output_text.done", [("item_id", item_id.into())])
    }

    pub fn content_part_done(item_id: &str) -> Self {
        event("response.content_part.done", [("item_id", item_id.into())])
    }

    pub fn arguments_delta(item_id: &str, delta: &str) -> Self {
        event(
            "response.function_call_arguments.delta",
            [("item_id", item_id.into()), ("delta", delta.into())],
        )
    }

    pub fn arguments_done(item_id: &str) -> Self {
        event(
            "response.function_call_arguments.done",
            [("item_id", item_id.into())],
        )
    }

    /// `output` holds the items as `*_done` carries them.
    pub fn response_completed(response_id: &str, output: &[Value]) -> Self {
        let response = json!({
            "id": response_id, "status": "completed", "output": output, "usage": USAGE.to_json(),
        });
        event("response.completed", [("response", response)])
    }
}

fn item_event(name: &str, item: &Value) -> Step {
    event(name, [("item", item.clone())])
}

/// An event whose `data` has `type` set to the event name, as in the recordings.
fn event<const N: usize>(name: &str, fields: [(&str, Value); N]) -> Step {
    let mut data = Map::from_iter([("type".to_owned(), Value::from(name))]);
    data.extend(fields.map(|(field, value)| (field.to_owned(), value)));
    Step::Event {
        event: Some(name.to_owned()),
        data: Some(Value::Object(data).to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_call_after_reasoning_without_summary_follows_transcript_4() {
        let steps = ResponseSteps::new()
            .reasoning([])
            .tool_call("read", r#"{"path":"src/main.rs"}"#)
            .build();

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
    fn text_after_reasoning_with_summary_follows_transcript_1() {
        let steps = ResponseSteps::new()
            .reasoning(["Liczę ", "17×23."])
            .text(["17 × 23", " = 391"])
            .build();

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
    fn two_tool_calls_follow_transcript_7() {
        let steps = ResponseSteps::new()
            .reasoning([])
            .tool_call("read", r#"{"path":"Cargo.toml"}"#)
            .tool_call("read", r#"{"path":"src/main.rs"}"#)
            .build();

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
    fn text_then_tool_call_follows_transcript_8() {
        let steps = ResponseSteps::new()
            .reasoning([])
            .text(["Sprawdzę plik."])
            .tool_call("read", r#"{"path":"src/main.rs"}"#)
            .build();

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
