//! Turns the items of a reply into the SSE events Azure sends: the response around the items
//! and how each event is written.

use serde_json::{Map, Value, json};

use crate::responses::builder::{Item, Usage};
use crate::responses::items;
use crate::scenario::Step;

const RESPONSE_ID: &str = "resp_1";

/// How the stream ends.
pub(crate) enum Ending<'a> {
    Completed,
    /// The model stopped early, e.g. at `max_output_tokens`.
    Incomplete {
        reason: &'a str,
    },
}

pub(crate) fn steps(items: &[Item], usage: &Usage, ending: &Ending) -> Vec<Step> {
    let mut stream = Stream::default();
    let started =
        json!({ "id": RESPONSE_ID, "status": "in_progress", "output": [], "usage": null });
    stream.push("response.created", fields([("response", started.clone())]));
    stream.push("response.in_progress", fields([("response", started)]));

    let cut_message = match ending {
        Ending::Completed => None,
        Ending::Incomplete { .. } => last_message(items),
    };
    let output = items::stream_items(&mut stream, items, cut_message);

    let (event_type, response) = finished_response(ending, output, usage);
    stream.push(event_type, fields([("response", response)]));
    stream.steps
}

/// The SSE events written so far.
#[derive(Default)]
pub(crate) struct Stream {
    steps: Vec<Step>,
}

impl Stream {
    /// Adds the event's `type` and `sequence_number` to `fields`.
    pub(crate) fn push(&mut self, event_type: &str, mut fields: Map<String, Value>) {
        fields.insert("type".to_owned(), event_type.into());
        fields.insert("sequence_number".to_owned(), self.steps.len().into());
        self.steps.push(Step::Event {
            event: Some(event_type.to_owned()),
            data: Some(Value::Object(fields).to_string()),
        });
    }
}

pub(crate) fn fields<const N: usize>(pairs: [(&str, Value); N]) -> Map<String, Value> {
    pairs
        .into_iter()
        .map(|(key, value)| (key.to_owned(), value))
        .collect()
}

/// Azure cuts the last message short when it stops early (transcript 6).
fn last_message(items: &[Item]) -> Option<usize> {
    items
        .iter()
        .rposition(|item| matches!(item, Item::Message { .. }))
}

/// The type of the last event and the response it carries.
fn finished_response(ending: &Ending, output: Vec<Value>, usage: &Usage) -> (&'static str, Value) {
    let mut response = fields([
        ("id", RESPONSE_ID.into()),
        ("output", output.into()),
        ("usage", usage_json(usage)),
    ]);
    let event_type = match ending {
        Ending::Completed => {
            response.insert("status".to_owned(), "completed".into());
            "response.completed"
        }
        Ending::Incomplete { reason } => {
            response.insert("status".to_owned(), "incomplete".into());
            response.insert("incomplete_details".to_owned(), json!({ "reason": reason }));
            "response.incomplete"
        }
    };
    (event_type, response.into())
}

fn usage_json(usage: &Usage) -> Value {
    json!({
        "input_tokens": usage.input_tokens,
        "input_tokens_details": { "cached_tokens": usage.cached_input_tokens },
        "output_tokens": usage.output_tokens,
        "output_tokens_details": { "reasoning_tokens": usage.reasoning_tokens },
        "total_tokens": usage.input_tokens + usage.output_tokens,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use crate::responses::Usage;
    use crate::responses::test_support::{events, field_of};
    use crate::scenario::Reply;

    const NO_SUMMARY: [&str; 0] = [];

    #[test]
    fn usage_goes_into_the_completed_response_in_azure_shape() {
        let reply = Reply::response()
            .text(["391"])
            .usage(Usage {
                input_tokens: 100,
                cached_input_tokens: 40,
                output_tokens: 20,
                reasoning_tokens: 8,
            })
            .build();

        let events = events(reply);
        let [completed] = field_of(&events, "response.completed", "response")[..] else {
            panic!("not one response.completed");
        };
        assert_eq!(
            completed.get("usage").unwrap(),
            &json!({
                "input_tokens": 100,
                "input_tokens_details": { "cached_tokens": 40 },
                "output_tokens": 20,
                "output_tokens_details": { "reasoning_tokens": 8 },
                "total_tokens": 120,
            })
        );
    }

    #[test]
    fn incomplete_response_ends_with_its_reason() {
        let reply = Reply::response()
            .text(["17 × 23 = 391, bo"])
            .build_incomplete("max_output_tokens");

        let events = events(reply);
        let last = events.last().unwrap();
        assert_eq!(last.pointer("/type").unwrap(), "response.incomplete");
        assert_eq!(last.pointer("/response/status").unwrap(), "incomplete");
        assert_eq!(
            last.pointer("/response/incomplete_details/reason").unwrap(),
            "max_output_tokens"
        );
    }

    #[test]
    fn incomplete_response_marks_its_last_message_incomplete() {
        let reply = Reply::response()
            .text(["Najpierw"])
            .text(["17 × 23 = 391, bo"])
            .build_incomplete("max_output_tokens");

        let events = events(reply);
        let statuses: Vec<&Value> = field_of(&events, "response.output_item.done", "item")
            .into_iter()
            .map(|item| &item["status"])
            .collect();
        assert_eq!(statuses, ["completed", "incomplete"]);
    }

    // The orders below are copied from `docs/api-transcripts.md`, with runs of one type merged.

    #[test]
    fn reasoning_then_text_comes_in_the_order_of_transcript_1() {
        let reply = Reply::response()
            .reasoning(["Liczę", " 17×23."])
            .text(["17 × 23", " = 391"])
            .build();

        assert_eq!(
            event_types(reply),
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
    fn tool_call_comes_in_the_order_of_transcript_4() {
        let reply = Reply::response()
            .reasoning(NO_SUMMARY)
            .tool_call("read", r#"{"path":"src/main.rs"}"#)
            .build();

        assert_eq!(
            event_types(reply),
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
    fn text_cut_by_the_output_limit_comes_in_the_order_of_transcript_6() {
        let reply = Reply::response()
            .reasoning(NO_SUMMARY)
            .text(["17 * 23 = 391", "\n\nWyjaśnienie"])
            .build_incomplete("max_output_tokens");

        assert_eq!(
            event_types(reply),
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
                "response.incomplete",
            ]
        );
    }

    #[test]
    fn two_tool_calls_come_in_the_order_of_transcript_7() {
        let reply = Reply::response()
            .reasoning(NO_SUMMARY)
            .tool_call("read", r#"{"path":"src/main.rs"}"#)
            .tool_call("read", r#"{"path":"Cargo.toml"}"#)
            .build();

        assert_eq!(
            event_types(reply),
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
    fn text_then_tool_call_comes_in_the_order_of_transcript_8() {
        let reply = Reply::response()
            .reasoning(NO_SUMMARY)
            .text(["I will read the file."])
            .tool_call("read", r#"{"path":"src/main.rs"}"#)
            .build();

        assert_eq!(
            event_types(reply),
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

    /// The type of each event, with runs of one type merged into one.
    fn event_types(reply: Reply) -> Vec<String> {
        let mut types: Vec<String> = events(reply)
            .into_iter()
            .map(|event| {
                event
                    .get("type")
                    .and_then(Value::as_str)
                    .unwrap()
                    .to_owned()
            })
            .collect();
        types.dedup();
        types
    }
}
