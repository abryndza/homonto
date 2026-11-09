//! Conversation history.

/// What the agent sends to a provider: the system prompt and the history so far.
pub struct Conversation {
    pub system_prompt: String,
    pub items: Vec<ResponseItem>,
    stored: Option<StoredResponse>,
}

/// The latest response the provider holds the history up to, so it needs only the later items.
#[derive(Clone)]
struct StoredResponse {
    id: String,
    item_count: usize,
}

/// A state of the conversation that `Conversation::rollback` can return to.
pub struct Checkpoint {
    item_count: usize,
    stored: Option<StoredResponse>,
}

impl Conversation {
    pub fn new(system_prompt: String, items: Vec<ResponseItem>) -> Self {
        Self {
            system_prompt,
            items,
            stored: None,
        }
    }

    pub fn checkpoint(&self) -> Checkpoint {
        Checkpoint {
            item_count: self.items.len(),
            stored: self.stored.clone(),
        }
    }

    /// Drops the items added since `checkpoint`, and the responses recorded since, which
    /// would otherwise point at the dropped items.
    pub fn rollback(&mut self, checkpoint: Checkpoint) {
        self.items.truncate(checkpoint.item_count);
        self.stored = checkpoint.stored;
    }

    /// Records that the provider now holds all current `items` and the system prompt,
    /// as the history of the response `id`. The cursor moves only when a response completes.
    pub fn record_stored_response(&mut self, id: String) {
        self.stored = Some(StoredResponse {
            id,
            item_count: self.items.len(),
        });
    }

    /// The id of the response the provider holds the history of, if any.
    pub fn stored_response_id(&self) -> Option<&str> {
        self.stored.as_ref().map(|stored| stored.id.as_str())
    }

    /// The items the provider doesn't hold yet. All items if no response is recorded.
    pub fn unstored_items(&self) -> impl Iterator<Item = &ResponseItem> {
        let stored_count = self.stored.as_ref().map_or(0, |stored| stored.item_count);
        self.items.iter().skip(stored_count)
    }
}

/// One piece of the conversation history.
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
    /// The model's hidden reasoning, encrypted by the API. `id` as for `Assistant`.
    Reasoning {
        id: Option<String>,
        encrypted: String,
    },
    /// The model's request to run a tool. `id` as for `Assistant`.
    ToolCall {
        id: Option<String>,
        call_id: String,
        name: String,
        /// The arguments as the model wrote them: a JSON string, not yet parsed.
        arguments: String,
    },
    /// The answer to the tool call with the same `call_id`. The API has no error flag:
    /// `is_error` is for the program and the user interface only.
    ToolAnswer {
        call_id: String,
        text: String,
        is_error: bool,
    },
}
