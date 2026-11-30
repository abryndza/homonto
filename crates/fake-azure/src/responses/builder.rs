use std::{marker::PhantomData, num::NonZeroUsize, time::Duration};

use axum::http::StatusCode;

use crate::responses::events::{self, Ending};
use crate::scenario::{Chunking, Reply};

/// The state of a [`GenericResponseBuilder`]: which methods it has.
pub trait ResponseBuilderKind {}

/// No method depends on the last item.
pub enum DefaultMode {}
impl ResponseBuilderKind for DefaultMode {}

/// The last item is a tool call, so `call_id` can change it.
pub enum ToolCallMode {}
impl ResponseBuilderKind for ToolCallMode {}

pub type ResponseBuilder = GenericResponseBuilder<DefaultMode>;

pub struct GenericResponseBuilder<Kind: ResponseBuilderKind> {
    items: Vec<Item>,
    usage: Usage,
    chunking: Option<Chunking>,
    kind: PhantomData<Kind>,
}

/// The token counts in `response.completed`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Usage {
    pub input_tokens: u64,
    /// Sent as `input_tokens_details.cached_tokens`.
    pub cached_input_tokens: u64,
    pub output_tokens: u64,
    /// Sent as `output_tokens_details.reasoning_tokens`.
    pub reasoning_tokens: u64,
}

impl Default for Usage {
    /// Different numbers, so a test sees two fields swapped.
    fn default() -> Self {
        Self {
            input_tokens: 11,
            cached_input_tokens: 3,
            output_tokens: 7,
            reasoning_tokens: 5,
        }
    }
}

pub(crate) enum Item {
    Reasoning {
        summary: Vec<String>,
    },
    Message {
        pieces: Vec<String>,
    },
    ToolCall {
        name: String,
        /// A JSON string, sent as given.
        arguments: String,
        /// `None` takes the next `call_N`.
        call_id: Option<String>,
    },
}

impl Reply {
    /// A streamed `200` response with no items yet.
    pub fn response() -> ResponseBuilder {
        GenericResponseBuilder {
            items: Vec::new(),
            usage: Usage::default(),
            chunking: None,
            kind: PhantomData,
        }
    }
}

impl<K: ResponseBuilderKind> GenericResponseBuilder<K> {
    /// A reasoning item with one summary part and one
    /// `response.reasoning_summary_text.delta` per piece. Without pieces it has no summary, as
    /// when the request asks for none.
    pub fn reasoning(
        mut self,
        summary: impl IntoIterator<Item = impl Into<String>>,
    ) -> ResponseBuilder {
        let summary = summary.into_iter().map(Into::into).collect();
        self.items.push(Item::Reasoning { summary });
        self.into_mode()
    }

    /// A message item with one `response.output_text.delta` per piece.
    pub fn text(mut self, pieces: impl IntoIterator<Item = impl Into<String>>) -> ResponseBuilder {
        let pieces = pieces.into_iter().map(Into::into).collect();
        self.items.push(Item::Message { pieces });
        self.into_mode()
    }

    /// A function call item; its arguments come in one `response.function_call_arguments.delta`.
    pub fn tool_call(
        mut self,
        name: impl Into<String>,
        arguments: impl Into<String>,
    ) -> GenericResponseBuilder<ToolCallMode> {
        self.items.push(Item::ToolCall {
            name: name.into(),
            arguments: arguments.into(),
            call_id: None,
        });
        self.into_mode()
    }

    pub fn usage(self, usage: Usage) -> ResponseBuilder {
        GenericResponseBuilder { usage, ..self }.into_mode()
    }

    /// Sends the body in chunks of `size` bytes with `delay` between them; see [`Chunking`].
    pub fn chunking(self, size: NonZeroUsize, delay: Duration) -> ResponseBuilder {
        let chunking = Some(Chunking { size, delay });
        GenericResponseBuilder { chunking, ..self }.into_mode()
    }

    /// Ends the stream with `response.completed`.
    pub fn build(self) -> Reply {
        self.finish(&Ending::Completed)
    }

    /// Ends the stream with `response.incomplete` and this `incomplete_details.reason`, e.g.
    /// `max_output_tokens`. The last message item is cut short: its status is `incomplete`.
    pub fn build_incomplete(self, reason: &str) -> Reply {
        self.finish(&Ending::Incomplete { reason })
    }

    fn finish(self, ending: &Ending) -> Reply {
        Reply::Stream {
            status: StatusCode::OK,
            steps: events::steps(&self.items, &self.usage, ending),
            chunking: self.chunking,
        }
    }

    fn into_mode<M: ResponseBuilderKind>(self) -> GenericResponseBuilder<M> {
        GenericResponseBuilder {
            items: self.items,
            usage: self.usage,
            chunking: self.chunking,
            kind: PhantomData,
        }
    }
}

impl GenericResponseBuilder<ToolCallMode> {
    /// Replaces the `call_N` id of the tool call just added, e.g. so calls in two replies
    /// don't share an id.
    pub fn call_id(mut self, id: impl Into<String>) -> ResponseBuilder {
        // `ToolCallMode` means the last item is a tool call.
        if let Some(Item::ToolCall { call_id, .. }) = self.items.last_mut() {
            *call_id = Some(id.into());
        }
        self.into_mode()
    }
}

#[cfg(test)]
mod tests {
    use std::{num::NonZeroUsize, time::Duration};

    use crate::scenario::{Chunking, Reply};

    #[test]
    fn chunking_reaches_the_reply() {
        let size = NonZeroUsize::new(7).unwrap();
        let delay = Duration::from_millis(5);

        let reply = Reply::response()
            .text(["391"])
            .chunking(size, delay)
            .build();

        let Reply::Stream { chunking, .. } = reply else {
            panic!("the reply is not a stream");
        };
        assert_eq!(chunking, Some(Chunking { size, delay }));
    }
}
