//! The events of each item: reasoning, message and tool call.

use serde_json::{Map, Value, json};

use crate::responses::builder::Item;
use crate::responses::events::{Stream, fields};

/// Streams the items and returns them as `response.output_item.done` carries them. The
/// message at `cut_message`, an output index, ends with status `incomplete`.
pub(crate) fn stream_items(
    stream: &mut Stream,
    items: &[Item],
    cut_message: Option<usize>,
) -> Vec<Value> {
    let mut writer = ItemWriter {
        stream,
        reasonings: 0,
        messages: 0,
        tool_calls: 0,
    };

    items
        .iter()
        .enumerate()
        .map(|(output_index, item)| {
            let message_status = if cut_message == Some(output_index) {
                "incomplete"
            } else {
                "completed"
            };
            writer.item(item, output_index, message_status)
        })
        .collect()
}

/// Counts the items of each kind, so their ids go `msg_1`, `msg_2`… in each reply.
struct ItemWriter<'a> {
    stream: &'a mut Stream,
    reasonings: usize,
    messages: usize,
    tool_calls: usize,
}

impl ItemWriter<'_> {
    fn item(&mut self, item: &Item, output_index: usize, message_status: &str) -> Value {
        match item {
            Item::Reasoning { summary } => self.reasoning(summary, output_index),
            Item::Message { pieces } => self.message(pieces, output_index, message_status),
            Item::ToolCall {
                name,
                arguments,
                call_id,
            } => self.tool_call(name, arguments, call_id.as_deref(), output_index),
        }
    }

    fn reasoning(&mut self, summary: &[String], output_index: usize) -> Value {
        self.reasonings += 1;
        let id = format!("rs_{}", self.reasonings);
        let encrypted_content = format!("ENCRYPTED_REASONING_PLACEHOLDER_{}", self.reasonings);
        let item = |summary: Value| {
            json!({
                "id": id, "type": "reasoning",
                "encrypted_content": encrypted_content, "summary": summary,
            })
        };

        self.push_item("response.output_item.added", output_index, item(json!([])));
        let parts = if summary.is_empty() {
            json!([])
        } else {
            json!([self.summary_part(summary, &id, output_index)])
        };

        let done = item(parts);
        self.push_item("response.output_item.done", output_index, done.clone());
        done
    }

    /// Streams one summary part made of the pieces and returns it.
    fn summary_part(&mut self, pieces: &[String], item_id: &str, output_index: usize) -> Value {
        let text = pieces.concat();
        let part = |text: &str| json!({ "type": "summary_text", "text": text });
        let at = fields([
            ("item_id", item_id.into()),
            ("output_index", output_index.into()),
            ("summary_index", 0.into()),
        ]);

        self.stream.push(
            "response.reasoning_summary_part.added",
            with(&at, "part", part("")),
        );
        for piece in pieces {
            self.stream.push(
                "response.reasoning_summary_text.delta",
                with(&at, "delta", piece.as_str().into()),
            );
        }
        self.stream.push(
            "response.reasoning_summary_text.done",
            with(&at, "text", text.as_str().into()),
        );
        self.stream.push(
            "response.reasoning_summary_part.done",
            with(&at, "part", part(&text)),
        );
        part(&text)
    }

    fn message(&mut self, pieces: &[String], output_index: usize, status: &str) -> Value {
        self.messages += 1;
        let id = format!("msg_{}", self.messages);
        let text = pieces.concat();
        let item = |status: &str, content: Value| {
            json!({
                "id": id, "type": "message", "status": status,
                "role": "assistant", "content": content,
            })
        };
        let part = |text: &str| json!({ "type": "output_text", "text": text });
        let at = fields([
            ("item_id", id.as_str().into()),
            ("output_index", output_index.into()),
            ("content_index", 0.into()),
        ]);

        self.push_item(
            "response.output_item.added",
            output_index,
            item("in_progress", json!([])),
        );
        self.stream
            .push("response.content_part.added", with(&at, "part", part("")));
        for piece in pieces {
            self.stream.push(
                "response.output_text.delta",
                with(&at, "delta", piece.as_str().into()),
            );
        }
        self.stream.push(
            "response.output_text.done",
            with(&at, "text", text.as_str().into()),
        );
        self.stream
            .push("response.content_part.done", with(&at, "part", part(&text)));

        let done = item(status, json!([part(&text)]));
        self.push_item("response.output_item.done", output_index, done.clone());
        done
    }

    fn tool_call(
        &mut self,
        name: &str,
        arguments: &str,
        call_id: Option<&str>,
        output_index: usize,
    ) -> Value {
        self.tool_calls += 1;
        let id = format!("fc_{}", self.tool_calls);
        let call_id = call_id.map_or_else(|| format!("call_{}", self.tool_calls), str::to_owned);
        let item = |status: &str, arguments: &str| {
            json!({
                "id": id, "type": "function_call", "status": status,
                "call_id": call_id, "name": name, "arguments": arguments,
            })
        };
        let at = fields([
            ("item_id", id.as_str().into()),
            ("output_index", output_index.into()),
        ]);

        self.push_item(
            "response.output_item.added",
            output_index,
            item("in_progress", ""),
        );
        self.stream.push(
            "response.function_call_arguments.delta",
            with(&at, "delta", arguments.into()),
        );
        self.stream.push(
            "response.function_call_arguments.done",
            with(&at, "arguments", arguments.into()),
        );

        let done = item("completed", arguments);
        self.push_item("response.output_item.done", output_index, done.clone());
        done
    }

    fn push_item(&mut self, event_type: &str, output_index: usize, item: Value) {
        self.stream.push(
            event_type,
            fields([("output_index", output_index.into()), ("item", item)]),
        );
    }
}

/// `location` with one more field.
fn with(location: &Map<String, Value>, key: &str, value: Value) -> Map<String, Value> {
    let mut fields = location.clone();
    fields.insert(key.to_owned(), value);
    fields
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use crate::responses::test_support::{events, field_of};
    use crate::scenario::Reply;

    #[test]
    fn text_pieces_arrive_as_deltas_in_order() {
        let reply = Reply::response().text(["17 × 23", " = 391"]).build();

        assert_eq!(
            field_of(&events(reply), "response.output_text.delta", "delta"),
            ["17 × 23", " = 391"]
        );
    }

    #[test]
    fn reasoning_summary_pieces_arrive_as_deltas_in_order() {
        let reply = Reply::response()
            .reasoning(["Liczę", " 17×23."])
            .text(["391"])
            .build();

        assert_eq!(
            field_of(
                &events(reply),
                "response.reasoning_summary_text.delta",
                "delta"
            ),
            ["Liczę", " 17×23."]
        );
    }

    #[test]
    fn each_reasoning_item_has_its_own_encrypted_content() {
        let reply = Reply::response()
            .reasoning(["first"])
            .reasoning(["second"])
            .build();

        let events = events(reply);
        let [first, second] = field_of(&events, "response.output_item.done", "item")[..] else {
            panic!("not two items");
        };
        let first = first.get("encrypted_content").unwrap();
        assert!(first.is_string());
        assert_ne!(Some(first), second.get("encrypted_content"));
    }

    #[test]
    fn tool_call_streams_its_arguments_in_one_delta() {
        let reply = Reply::response()
            .tool_call("read", r#"{"path":"src/main.rs"}"#)
            .build();

        assert_eq!(
            field_of(
                &events(reply),
                "response.function_call_arguments.delta",
                "delta"
            ),
            [r#"{"path":"src/main.rs"}"#]
        );
    }

    #[test]
    fn completed_tool_call_has_its_name_arguments_and_call_id() {
        let reply = Reply::response()
            .tool_call("read", r#"{"path":"src/main.rs"}"#)
            .build();

        let events = events(reply);
        let [item] = field_of(&events, "response.output_item.done", "item")[..] else {
            panic!("not one item");
        };
        assert_eq!(item.get("name").unwrap(), "read");
        assert_eq!(item.get("arguments").unwrap(), r#"{"path":"src/main.rs"}"#);
        assert_eq!(item.get("call_id").unwrap(), "call_1");
    }

    #[test]
    fn tool_calls_take_call_ids_in_order() {
        let reply = Reply::response()
            .tool_call("read", "{}")
            .tool_call("read", "{}")
            .build();

        assert_eq!(call_ids(reply), ["call_1", "call_2"]);
    }

    #[test]
    fn call_id_replaces_the_id_of_the_tool_call_before_it() {
        let reply = Reply::response()
            .tool_call("read", "{}")
            .call_id("call_from_test")
            .tool_call("read", "{}")
            .build();

        assert_eq!(call_ids(reply), ["call_from_test", "call_2"]);
    }

    fn call_ids(reply: Reply) -> Vec<Value> {
        field_of(&events(reply), "response.output_item.done", "item")
            .into_iter()
            .map(|item| item["call_id"].clone())
            .collect()
    }
}
