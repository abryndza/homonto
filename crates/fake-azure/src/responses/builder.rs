use std::{marker::PhantomData, num::NonZeroUsize, time::Duration};

use axum::http::StatusCode;

use crate::responses::events::{self, Ending};
use crate::scenario::{Chunking, Reply};

/// The state of a [`GenericResponseBuilder`]: which methods it has.
pub trait ResponseBuilderKind {
    /// The item the builder still holds apart from `items`, so a method of this state can change
    /// it.
    #[doc(hidden)]
    type Pending;

    #[doc(hidden)]
    fn into_items(pending: Self::Pending) -> Vec<Item>;
}

/// No method depends on the last item.
pub enum DefaultMode {}
impl ResponseBuilderKind for DefaultMode {
    type Pending = ();

    fn into_items((): ()) -> Vec<Item> {
        Vec::new()
    }
}

/// The last item is a tool call, so `call_id` can change it.
pub enum ToolCallMode {}
impl ResponseBuilderKind for ToolCallMode {
    type Pending = ToolCallItem;

    fn into_items(pending: ToolCallItem) -> Vec<Item> {
        vec![Item::ToolCall(pending)]
    }
}

pub type ResponseBuilder = GenericResponseBuilder<DefaultMode>;

pub struct GenericResponseBuilder<Kind: ResponseBuilderKind> {
    items: Vec<Item>,
    usage: Usage,
    chunking: Option<Chunking>,
    /// The last item in `ToolCallMode`; in `items` once another method is called.
    pending: Kind::Pending,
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

pub enum Item {
    Reasoning { summary: Vec<String> },
    Message { pieces: Vec<String> },
    ToolCall(ToolCallItem),
}

pub struct ToolCallItem {
    pub name: String,
    /// A JSON string, sent as given.
    pub arguments: String,
    /// `None` takes the next `call_N`.
    pub call_id: Option<String>,
}

impl Reply {
    /// A streamed `200` response with no items yet.
    pub fn response() -> ResponseBuilder {
        ResponseBuilder::new(Vec::new(), Usage::default(), None, ())
    }
}

impl<K: ResponseBuilderKind> GenericResponseBuilder<K> {
    /// A reasoning item with one summary part and one
    /// `response.reasoning_summary_text.delta` per piece. Without pieces it has no summary, as
    /// when the request asks for none.
    pub fn reasoning(
        self,
        summary: impl IntoIterator<Item = impl Into<String>>,
    ) -> ResponseBuilder {
        let summary = summary.into_iter().map(Into::into).collect();
        self.push(Item::Reasoning { summary })
    }

    /// A message item with one `response.output_text.delta` per piece.
    pub fn text(self, pieces: impl IntoIterator<Item = impl Into<String>>) -> ResponseBuilder {
        let pieces = pieces.into_iter().map(Into::into).collect();
        self.push(Item::Message { pieces })
    }

    /// A function call item; its arguments come in one `response.function_call_arguments.delta`.
    pub fn tool_call(
        self,
        name: impl Into<String>,
        arguments: impl Into<String>,
    ) -> GenericResponseBuilder<ToolCallMode> {
        self.settle().with_pending(ToolCallItem {
            name: name.into(),
            arguments: arguments.into(),
            call_id: None,
        })
    }

    pub fn usage(self, usage: Usage) -> ResponseBuilder {
        ResponseBuilder {
            usage,
            ..self.settle()
        }
    }

    /// Sends the body in chunks of `size` bytes with `delay` between them; see [`Chunking`].
    pub fn chunking(self, size: NonZeroUsize, delay: Duration) -> ResponseBuilder {
        let chunking = Some(Chunking { size, delay });
        ResponseBuilder {
            chunking,
            ..self.settle()
        }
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
        let this = self.settle();
        Reply::Stream {
            status: StatusCode::OK,
            steps: events::steps(&this.items, &this.usage, ending),
            chunking: this.chunking,
        }
    }

    fn push(self, item: Item) -> ResponseBuilder {
        let mut this = self.settle();
        this.items.push(item);
        this
    }

    /// Moves the pending item into `items`.
    fn settle(self) -> ResponseBuilder {
        let mut items = self.items;
        items.extend(K::into_items(self.pending));
        ResponseBuilder::new(items, self.usage, self.chunking, ())
    }

    /// The only place that lists the fields; the pending item of `self` is dropped.
    fn new(
        items: Vec<Item>,
        usage: Usage,
        chunking: Option<Chunking>,
        pending: K::Pending,
    ) -> Self {
        Self {
            items,
            usage,
            chunking,
            pending,
            kind: PhantomData,
        }
    }

    fn with_pending<N: ResponseBuilderKind>(
        self,
        pending: N::Pending,
    ) -> GenericResponseBuilder<N> {
        GenericResponseBuilder::new(self.items, self.usage, self.chunking, pending)
    }
}

impl GenericResponseBuilder<ToolCallMode> {
    /// Replaces the `call_N` id of the tool call just added, e.g. so calls in two replies
    /// don't share an id.
    pub fn call_id(mut self, id: impl Into<String>) -> ResponseBuilder {
        self.pending.call_id = Some(id.into());
        self.settle()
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
