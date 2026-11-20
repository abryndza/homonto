pub struct Conversation {
    pub system_prompt: String,
    pub items: Vec<ResponseItem>,
    stored: Option<StoredResponse>,
}

/// The latest response the provider holds the history up to, so it needs only the later items.
struct StoredResponse {
    id: String,
    item_count: usize,
}

impl Conversation {
    pub fn new(system_prompt: String, items: Vec<ResponseItem>) -> Self {
        Self {
            system_prompt,
            items,
            stored: None,
        }
    }

    /// Records that the provider now holds all current `items` and the system prompt,
    /// as the history of the response `id`. The cursor moves only when a response completes.
    pub fn record_stored_response(&mut self, id: String) {
        self.stored = Some(StoredResponse {
            id,
            item_count: self.items.len(),
        });
    }

    pub fn stored_response_id(&self) -> Option<&str> {
        self.stored.as_ref().map(|stored| stored.id.as_str())
    }

    /// All items if no response is recorded.
    pub fn unstored_items(&self) -> impl Iterator<Item = &ResponseItem> {
        let stored_count = self.stored.as_ref().map_or(0, |stored| stored.item_count);
        self.items.iter().skip(stored_count)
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
