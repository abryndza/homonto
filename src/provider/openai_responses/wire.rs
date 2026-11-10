//! JSON shapes of the Responses API. Only the fields the provider uses are listed.

use serde::{Deserialize, Serialize};

#[derive(Serialize)]
pub(super) struct Request<'a> {
    pub model: &'static str,
    pub stream: bool,
    pub store: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub previous_response_id: Option<&'a str>,
    pub include: [&'static str; 1],
    pub reasoning: ReasoningConfig,
    pub tools: Vec<Tool>,
    pub input: Vec<InputItem<'a>>,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(super) enum Tool {
    Function {
        name: &'static str,
        description: &'static str,
        parameters: serde_json::Value,
        /// The API then rejects arguments that don't follow `parameters`.
        strict: bool,
    },
}

#[derive(Serialize)]
pub(super) struct ReasoningConfig {
    pub effort: &'static str,
    pub summary: &'static str,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(super) enum SummaryPart<'a> {
    SummaryText { text: &'a str },
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(super) enum InputItem<'a> {
    Message {
        #[serde(skip_serializing_if = "Option::is_none")]
        id: Option<&'a str>,
        role: &'static str,
        content: Vec<InputContent<'a>>,
    },
    Reasoning {
        #[serde(skip_serializing_if = "Option::is_none")]
        id: Option<&'a str>,
        /// The API rejects a reasoning item without `summary`, even an empty one.
        summary: Vec<SummaryPart<'a>>,
        encrypted_content: &'a str,
    },
    FunctionCall {
        #[serde(skip_serializing_if = "Option::is_none")]
        id: Option<&'a str>,
        call_id: &'a str,
        name: &'a str,
        arguments: &'a str,
    },
    FunctionCallOutput {
        call_id: &'a str,
        output: &'a str,
    },
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(super) enum InputContent<'a> {
    InputText { text: &'a str },
    OutputText { text: &'a str },
}

#[derive(Deserialize)]
#[serde(tag = "type")]
pub(super) enum StreamEvent {
    #[serde(rename = "response.output_text.delta")]
    OutputTextDelta { delta: String },

    #[serde(rename = "response.reasoning_summary_part.added")]
    ReasoningSummaryPartAdded,

    #[serde(rename = "response.reasoning_summary_part.done")]
    ReasoningSummaryPartDone { part: SummaryText },

    #[serde(rename = "response.output_item.done")]
    OutputItemDone { item: OutputItem },

    #[serde(rename = "response.completed")]
    Completed { response: CompletedResponse },

    #[serde(rename = "response.failed")]
    Failed { response: FailedResponse },

    #[serde(rename = "response.incomplete")]
    Incomplete { response: IncompleteResponse },

    #[serde(rename = "error")]
    Error(ApiError),

    #[serde(other)]
    Ignored,
}

/// A part of a reasoning summary; the API has only `summary_text` parts.
#[derive(Deserialize)]
pub(super) struct SummaryText {
    pub text: String,
}

#[derive(Deserialize)]
#[serde(tag = "type")]
pub(super) enum OutputItem {
    #[serde(rename = "message")]
    Message {
        id: Option<String>,
        role: String,
        content: Vec<OutputContent>,
    },
    #[serde(rename = "reasoning")]
    Reasoning {
        id: Option<String>,
        encrypted_content: String,
        #[serde(default)]
        summary: Vec<SummaryText>,
    },
    /// The streamed argument deltas are ignored: this event has the whole call.
    #[serde(rename = "function_call")]
    FunctionCall {
        id: Option<String>,
        call_id: String,
        name: String,
        arguments: String,
    },
    #[serde(other)]
    Ignored,
}

#[derive(Deserialize)]
#[serde(tag = "type")]
pub(super) enum OutputContent {
    #[serde(rename = "output_text")]
    OutputText { text: String },
    #[serde(other)]
    Ignored,
}

#[derive(Deserialize)]
pub(super) struct CompletedResponse {
    pub id: String,
    pub usage: Usage,
}

#[derive(Deserialize)]
pub(super) struct Usage {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub output_tokens_details: OutputTokensDetails,
}

#[derive(Deserialize)]
pub(super) struct OutputTokensDetails {
    pub reasoning_tokens: u64,
}

#[derive(Deserialize)]
pub(super) struct FailedResponse {
    pub error: ApiError,
}

#[derive(Deserialize)]
pub(super) struct IncompleteResponse {
    pub incomplete_details: IncompleteDetails,
}

#[derive(Deserialize)]
pub(super) struct IncompleteDetails {
    pub reason: String,
}

/// The body of a response with an error status.
#[derive(Deserialize)]
pub(super) struct ErrorResponse {
    pub error: ApiError,
}

#[derive(Deserialize)]
pub(super) struct ApiError {
    pub code: Option<String>,
    pub message: String,
}
