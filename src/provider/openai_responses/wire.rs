//! Private serde types of the OpenAI Responses wire format.

use serde::{Deserialize, Serialize};

#[derive(Serialize)]
pub(super) struct Request<'a> {
    pub model: &'static str,
    pub stream: bool,
    pub store: bool,
    pub include: [&'static str; 1],
    pub reasoning: Reasoning,
    pub input: Vec<InputItem<'a>>,
}

/// Reasoning settings. No `summary`: summaries are neither requested nor stored.
#[derive(Serialize)]
pub(super) struct Reasoning {
    pub effort: &'static str,
}

#[derive(Serialize)]
#[serde(untagged)]
pub(super) enum InputItem<'a> {
    Message(InputMessage<'a>),
    Reasoning(InputReasoning<'a>),
}

/// The API requires `summary`, even when empty.
#[derive(Serialize)]
pub(super) struct InputReasoning<'a> {
    #[serde(rename = "type")]
    pub kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<&'a str>,
    pub summary: [(); 0],
    pub encrypted_content: &'a str,
}

#[derive(Serialize)]
pub(super) struct InputMessage<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<&'a str>,
    pub role: &'static str,
    pub content: Vec<ContentPart<'a>>,
}

#[derive(Serialize)]
pub(super) struct ContentPart<'a> {
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub text: &'a str,
}

#[derive(Deserialize)]
#[serde(tag = "type")]
pub(super) enum StreamEvent {
    #[serde(rename = "response.output_text.delta")]
    OutputTextDelta { delta: String },
    #[serde(rename = "response.output_item.done")]
    OutputItemDone { item: OutputItem },
    #[serde(rename = "response.completed")]
    Completed { response: CompletedResponse },
    #[serde(rename = "response.failed")]
    Failed { response: FailedResponse },
    #[serde(rename = "response.incomplete")]
    Incomplete { response: IncompleteResponse },
    /// Standalone error event. The code and message are top-level in the documented
    /// shape; a nested `error` object is accepted too.
    #[serde(rename = "error")]
    Error {
        code: Option<String>,
        message: Option<String>,
        error: Option<WireError>,
    },
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
pub(super) struct IncompleteResponse {
    pub incomplete_details: Option<IncompleteDetails>,
}

#[derive(Deserialize)]
pub(super) struct IncompleteDetails {
    pub reason: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct FailedResponse {
    pub error: Option<WireError>,
}

#[derive(Deserialize)]
pub(super) struct WireError {
    pub code: Option<String>,
    pub message: Option<String>,
}

#[derive(Deserialize)]
#[serde(tag = "type")]
pub(super) enum OutputItem {
    #[serde(rename = "message")]
    Message {
        id: Option<String>,
        role: String,
        content: Vec<OutputPart>,
    },
    #[serde(rename = "reasoning")]
    Reasoning {
        id: Option<String>,
        encrypted_content: String,
    },
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
#[serde(tag = "type")]
pub(super) enum OutputPart {
    #[serde(rename = "output_text")]
    OutputText { text: String },
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
pub(super) struct CompletedResponse {
    pub usage: WireUsage,
}

#[derive(Deserialize)]
pub(super) struct WireUsage {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub output_tokens_details: OutputTokensDetails,
}

#[derive(Deserialize)]
pub(super) struct OutputTokensDetails {
    pub reasoning_tokens: u64,
}
