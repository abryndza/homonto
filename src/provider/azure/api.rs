//! API types for the request side of the Azure Responses API.

use serde::Serialize;

#[derive(Debug, Serialize)]
pub(super) struct Request<'a> {
    pub(super) model: &'a str,
    pub(super) instructions: &'a str,
    pub(super) input: &'a [InputItem],
    pub(super) stream: bool,
    pub(super) store: bool,
    pub(super) include: [&'static str; 1],
    pub(super) reasoning: Reasoning,
}

#[derive(Debug, Serialize)]
pub(super) struct Reasoning {
    pub(super) effort: &'static str,
    pub(super) summary: &'static str,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub(super) enum InputItem {
    /// The short form `{role, content}`, which the API takes without a `type`.
    Message {
        role: Role,
        content: String,
    },
    Typed(TypedItem),
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Role {
    User,
    Assistant,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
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
