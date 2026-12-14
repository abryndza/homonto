//! API types of the Azure Responses API: the request body and the streamed events.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::provider::{Effort, ToolSpec, Usage};

#[derive(Debug, Serialize)]
pub(super) struct Request<'a> {
    pub(super) model: &'a str,
    pub(super) instructions: &'a str,
    pub(super) input: &'a [InputItem],
    pub(super) tools: &'a [Tool],
    pub(super) stream: bool,
    pub(super) store: bool,
    pub(super) include: [Include; 1],
    pub(super) reasoning: Reasoning,
}

/// Serializes with `"type": "function"`, the only kind of tool we send.
#[derive(Debug, Serialize)]
#[serde(tag = "type", rename = "function")]
pub(super) struct Tool {
    name: &'static str,
    description: &'static str,
    parameters: Value,
    /// The API then makes the model's arguments follow the schema.
    strict: bool,
}

impl From<ToolSpec> for Tool {
    fn from(spec: ToolSpec) -> Self {
        Self {
            name: spec.name,
            description: spec.description,
            parameters: spec.parameters,
            strict: true,
        }
    }
}

#[derive(Debug, Serialize)]
pub(super) enum Include {
    #[serde(rename = "reasoning.encrypted_content")]
    ReasoningEncryptedContent,
}

#[derive(Debug, Serialize)]
pub(super) struct Reasoning {
    pub(super) effort: ReasoningEffort,
    pub(super) summary: Summary,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum ReasoningEffort {
    Low,
    Medium,
    High,
}

impl From<Effort> for ReasoningEffort {
    fn from(effort: Effort) -> Self {
        match effort {
            Effort::Low => Self::Low,
            Effort::Medium => Self::Medium,
            Effort::High => Self::High,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Summary {
    Auto,
}

#[derive(Debug, Serialize)]
#[serde(untagged)]
pub(super) enum InputItem {
    /// The short form `{role, content}`, which the API takes without a `type`.
    Message {
        role: Role,
        content: String,
    },
    Typed(TypedItem),
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Role {
    User,
    Assistant,
}

#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(super) enum TypedItem {
    FunctionCall {
        call_id: String,
        name: String,
        arguments: String,
    },
    FunctionCallOutput {
        call_id: String,
        output: String,
    },
    /// Reasoning from an earlier response of this turn, so the model goes on from it.
    Reasoning {
        /// The API requires the field. The summary was already shown, so it goes back empty.
        summary: [String; 0],
        encrypted_content: String,
    },
}

/// The `data` of one SSE event, by its `type`. Only the fields the provider reads.
#[derive(Debug, Deserialize)]
#[serde(tag = "type")]
pub(super) enum StreamEvent {
    #[serde(rename = "response.output_text.delta")]
    TextDelta { delta: String },
    #[serde(rename = "response.reasoning_summary_part.added")]
    ReasoningSummaryPartAdded,
    #[serde(rename = "response.reasoning_summary_text.delta")]
    ReasoningSummaryDelta { delta: String },
    #[serde(rename = "response.output_item.done")]
    ItemDone { item: OutputItem },
    #[serde(rename = "response.completed")]
    Completed { response: CompletedResponse },
    #[serde(rename = "response.failed")]
    Failed { response: FailedResponse },
    #[serde(rename = "response.incomplete")]
    Incomplete { response: IncompleteResponse },
    #[serde(other)]
    Other,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(super) enum OutputItem {
    Message {
        content: Vec<ContentPart>,
    },
    FunctionCall {
        call_id: String,
        name: String,
        arguments: String,
    },
    Reasoning {
        encrypted_content: String,
    },
    #[serde(other)]
    Other,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(super) enum ContentPart {
    OutputText {
        text: String,
    },
    #[serde(other)]
    Other,
}

#[derive(Debug, Deserialize)]
pub(super) struct CompletedResponse {
    pub(super) usage: ResponseUsage,
}

#[derive(Debug, Deserialize)]
pub(super) struct ResponseUsage {
    /// Includes the cached tokens.
    pub(super) input_tokens: u64,
    pub(super) input_tokens_details: InputTokensDetails,
    pub(super) output_tokens: u64,
    pub(super) output_tokens_details: OutputTokensDetails,
}

#[derive(Debug, Deserialize)]
pub(super) struct InputTokensDetails {
    pub(super) cached_tokens: u64,
}

#[derive(Debug, Deserialize)]
pub(super) struct OutputTokensDetails {
    pub(super) reasoning_tokens: u64,
}

impl From<ResponseUsage> for Usage {
    fn from(usage: ResponseUsage) -> Self {
        Self {
            input_tokens: usage.input_tokens,
            cached_input_tokens: usage.input_tokens_details.cached_tokens,
            output_tokens: usage.output_tokens,
            reasoning_tokens: usage.output_tokens_details.reasoning_tokens,
        }
    }
}

#[derive(Debug, Deserialize)]
pub(super) struct FailedResponse {
    pub(super) error: ApiError,
}

#[derive(Debug, Deserialize)]
pub(super) struct ErrorBody {
    pub(super) error: ApiError,
}

#[derive(Debug, Deserialize)]
pub(super) struct ApiError {
    pub(super) code: Option<ErrorCode>,
    pub(super) message: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum ErrorCode {
    RateLimitExceeded,
    InsufficientQuota,
    ContextLengthExceeded,
    ServerError,
    #[serde(other)]
    Other,
}

#[derive(Debug, Deserialize)]
pub(super) struct IncompleteResponse {
    pub(super) incomplete_details: IncompleteDetails,
}

#[derive(Debug, Deserialize)]
pub(super) struct IncompleteDetails {
    pub(super) reason: String,
}
