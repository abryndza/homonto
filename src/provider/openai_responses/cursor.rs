use std::sync::Arc;

use super::OpenAiResponsesConfig;
use crate::provider::{Cursor, ProviderCursor};

/// The stored response a request can continue from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::provider) struct StoredResponse {
    pub(super) id: String,
    /// How many of the conversation's items the API holds as the history of `id`.
    pub(super) item_count: usize,
    scope: Arc<Scope>,
}

/// The settings a stored response is continued under. It is not verified that the API accepts
/// `previous_response_id` after a change of any of them, so any change makes the cursor unusable.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Scope {
    base_url: String,
    model: String,
    reasoning_effort: String,
}

impl Scope {
    pub(super) fn of(config: &OpenAiResponsesConfig) -> Self {
        Self {
            base_url: config.base_url.clone(),
            model: config.model.clone(),
            reasoning_effort: config.reasoning_effort.clone(),
        }
    }
}

/// The stored response to continue from, or `None` if the request must send the whole history.
pub(super) fn usable<'a>(
    cursor: Option<&'a ProviderCursor>,
    item_count: usize,
    scope: &Scope,
) -> Option<&'a StoredResponse> {
    let ProviderCursor(Cursor::OpenAiResponses(stored)) = cursor?;
    (stored.item_count <= item_count && *stored.scope == *scope).then_some(stored)
}

/// Counts the items a response adds to the request's items, for the cursor at its end.
pub(super) struct NextCursor {
    item_count: usize,
    scope: Arc<Scope>,
}

impl NextCursor {
    pub(super) fn new(request_item_count: usize, scope: Arc<Scope>) -> Self {
        Self {
            item_count: request_item_count,
            scope,
        }
    }

    pub(super) fn item_completed(&mut self) {
        self.item_count += 1;
    }

    pub(super) fn at(&self, response_id: String) -> ProviderCursor {
        ProviderCursor(Cursor::OpenAiResponses(StoredResponse {
            id: response_id,
            item_count: self.item_count,
            scope: Arc::clone(&self.scope),
        }))
    }
}
