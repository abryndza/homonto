pub mod fake_openai_server;

use std::{error::Error, sync::Arc, time::Duration};

use fake_openai_server::{Script, Step};
use serde_json::{Value, json};

use harness::{
    conversation::{Conversation, ResponseItem},
    provider::{
        Provider,
        openai_responses::{OpenAiResponsesConfig, OpenAiResponsesProvider},
    },
};

pub type TestResult = Result<(), Box<dyn Error>>;

pub const IDLE_TIMEOUT: Duration = Duration::from_millis(200);

pub const STREAMED_ANSWER: &[u8] = include_bytes!("../../fixtures/streamed_answer.sse");

pub const STREAMED_FUNCTION_CALL: &[u8] =
    include_bytes!("../../fixtures/streamed_function_call.sse");

pub fn provider(base_url: &str) -> Arc<dyn Provider> {
    provider_with_idle_timeout(base_url, IDLE_TIMEOUT)
}

pub fn provider_with_idle_timeout(base_url: &str, idle_timeout: Duration) -> Arc<dyn Provider> {
    provider_from(OpenAiResponsesConfig {
        idle_timeout,
        ..test_config(base_url)
    })
}

pub fn provider_from(config: OpenAiResponsesConfig) -> Arc<dyn Provider> {
    Arc::new(OpenAiResponsesProvider::new(config))
}

pub fn test_config(base_url: &str) -> OpenAiResponsesConfig {
    OpenAiResponsesConfig {
        base_url: base_url.to_owned(),
        api_key: "test-key".to_owned(),
        idle_timeout: IDLE_TIMEOUT,
        model: "gpt-5-mini".to_owned(),
        reasoning_effort: "high".to_owned(),
        reasoning_summary: "auto".to_owned(),
    }
}

pub fn question() -> Conversation {
    Conversation::new(
        "You are a helpful assistant.".to_owned(),
        vec![ResponseItem::User {
            text: "Ile to 17*23?".to_owned(),
        }],
    )
}

pub fn answer_with(steps: Vec<Step>) -> Script {
    Script { status: 200, steps }
}

pub fn answer_with_events(events: &[Value]) -> Script {
    answer_with(vec![Step::Send(sse(events))])
}

/// An SSE body with one `data:` event per JSON value.
pub fn sse(events: &[Value]) -> Vec<u8> {
    events
        .iter()
        .flat_map(|event| format!("data: {event}\n\n").into_bytes())
        .collect()
}

pub fn message_done(role: &str, content: &Value) -> Value {
    json!({
        "type": "response.output_item.done",
        "item": { "id": "msg_a01", "type": "message", "role": role, "content": content },
    })
}

pub fn completed_response() -> Value {
    json!({
        "type": "response.completed",
        "response": {
            "id": "resp_a01",
            "usage": {
                "input_tokens": 10,
                "output_tokens": 5,
                "output_tokens_details": { "reasoning_tokens": 2 },
            },
        },
    })
}
