//! API types for the request side of the Azure Responses API.

use serde::Serialize;

use crate::provider::Effort;

#[derive(Debug, Serialize)]
pub(super) struct Request<'a> {
    pub(super) model: &'a str,
    pub(super) instructions: &'a str,
    pub(super) input: &'a [InputItem],
    pub(super) stream: bool,
    pub(super) store: bool,
    pub(super) include: [Include; 1],
    pub(super) reasoning: Reasoning,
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
}
