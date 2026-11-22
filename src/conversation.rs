use serde_json::Value;

pub struct Conversation {
    pub system_prompt: String,
    pub items: Vec<ResponseItem>,
}

impl Conversation {
    pub fn new(system_prompt: String, items: Vec<ResponseItem>) -> Self {
        Self {
            system_prompt,
            items,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResponseItem {
    User {
        text: String,
    },
    /// `id` is the API's id, when the item came from the API.
    Assistant {
        id: Option<String>,
        text: String,
    },
    /// `id` as for `Assistant`.
    Reasoning {
        id: Option<String>,
        encrypted: String,
        summary: Vec<String>,
    },
    /// `id` as for `Assistant`.
    ToolCall {
        id: Option<String>,
        call_id: String,
        name: String,
        /// The arguments as the model wrote them: a JSON string, not yet parsed.
        arguments: String,
    },
    /// The API has no error flag: `is_error` is for the program and the user interface only.
    ToolAnswer {
        call_id: String,
        text: String,
        is_error: bool,
    },
}

/// What the model is told about a tool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolSpec {
    pub name: &'static str,
    pub description: &'static str,
    /// A JSON schema for the strict mode of the API: `additionalProperties` is `false`
    /// and `required` lists every property.
    pub parameters: Value,
}
