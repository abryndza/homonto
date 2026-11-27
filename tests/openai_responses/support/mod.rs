pub mod fake_openai_server;

use std::{error::Error, sync::Arc, time::Duration};

use fake_openai_server::{Script, Step};
use futures_util::StreamExt;
use serde_json::{Value, json};

use harness::{
    conversation::{ResponseItem, ToolSpec},
    provider::{
        ModelEvent, ModelRequest, Provider, ProviderCursor,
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

pub const SYSTEM_PROMPT: &str = "You are a helpful assistant.";

pub fn question() -> Vec<ResponseItem> {
    vec![user("Ile to 17*23?")]
}

pub fn user(text: &str) -> ResponseItem {
    ResponseItem::User {
        text: text.to_owned(),
    }
}

/// A request for `items` without a cursor.
pub fn request(items: &[ResponseItem]) -> ModelRequest<'_> {
    ModelRequest {
        system_prompt: SYSTEM_PROMPT,
        items,
        tools: &[],
        cursor: None,
    }
}

/// A request for `items` that offers `tools`, without a cursor.
pub fn request_with_tools<'a>(
    items: &'a [ResponseItem],
    tools: &'a [ToolSpec],
) -> ModelRequest<'a> {
    ModelRequest {
        tools,
        ..request(items)
    }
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

/// The items and the cursor a caller keeps between requests.
pub struct History {
    pub items: Vec<ResponseItem>,
    pub cursor: Option<ProviderCursor>,
}

impl History {
    pub fn of(items: Vec<ResponseItem>) -> Self {
        Self {
            items,
            cursor: None,
        }
    }
}

/// What the agent does with one response: adds the completed items to the history and keeps
/// the cursor from `Done`.
pub async fn run_turn(
    provider: &dyn Provider,
    history: &mut History,
) -> Result<(), Box<dyn Error>> {
    let request = ModelRequest {
        system_prompt: SYSTEM_PROMPT,
        items: &history.items,
        tools: &[],
        cursor: history.cursor.as_ref(),
    };
    let mut stream = provider.stream(request).await?;
    while let Some(event) = stream.next().await {
        match event? {
            ModelEvent::TextChunk(_)
            | ModelEvent::ReasoningPartStarted
            | ModelEvent::ReasoningPartFinished(_) => {}
            ModelEvent::ItemCompleted(item) => history.items.push(item),
            ModelEvent::Done { cursor, .. } => history.cursor = cursor,
        }
    }
    Ok(())
}
