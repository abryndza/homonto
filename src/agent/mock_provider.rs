//! A provider for tests: it keeps the conversation like a real one and plays back scripted
//! responses.

use std::future::ready;
use std::sync::{Arc, Mutex};
use std::vec::IntoIter;

use async_trait::async_trait;
use futures_util::StreamExt;
use futures_util::stream;
use tokio::sync::Notify;

use crate::provider::{
    ConversationItem, Effort, Input, ModelEvent, ModelEvents, Provider, ProviderError,
};

/// One step of a scripted response.
pub(super) enum Step {
    Event(Result<ModelEvent, ProviderError>),
    /// The stream waits here until the test calls `notify_one`, so a test can act while a
    /// response is half-way, whichever `select!` branch would win.
    Hold(Arc<Notify>),
}

/// How one request is answered.
pub(super) enum Response {
    /// `stream` fails before the stream starts.
    Fails(ProviderError),
    Streams(Vec<Step>),
    /// `stream` waits until the test calls `notify_one`, then streams `steps`. The request is
    /// recorded first, so the test can cancel while the provider is still connecting.
    Connects {
        release: Arc<Notify>,
        steps: Vec<Step>,
    },
}

/// What the provider received with one request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Request {
    pub model: String,
    pub effort: Effort,
    /// The whole conversation at the time of the request.
    pub conversation: Vec<ConversationItem>,
}

/// Lets a test read the requests after the provider moved into the agent loop.
pub(super) type Requests = Arc<Mutex<Vec<Request>>>;

pub(super) struct MockProvider {
    responses: IntoIter<Response>,
    conversation: Vec<ConversationItem>,
    requests: Requests,
}

impl MockProvider {
    /// Answers the requests with `responses`, one per request, in order.
    pub(super) fn new(responses: Vec<Response>) -> (Self, Requests) {
        let requests = Requests::default();
        let provider = Self {
            responses: responses.into_iter(),
            conversation: Vec::new(),
            requests: Arc::clone(&requests),
        };
        (provider, requests)
    }
}

#[async_trait]
impl Provider for MockProvider {
    fn push(&mut self, input: Input) {
        self.conversation.push(match input {
            Input::UserMessage(text) => ConversationItem::User { text },
            Input::ToolAnswer { call_id, text } => ConversationItem::ToolAnswer { call_id, text },
        });
    }

    async fn stream<'a>(
        &'a mut self,
        model: &str,
        effort: Effort,
    ) -> Result<ModelEvents<'a>, ProviderError> {
        self.requests
            .lock()
            .expect("a test thread panicked")
            .push(Request {
                model: model.to_owned(),
                effort,
                conversation: self.conversation.clone(),
            });
        let steps = match self
            .responses
            .next()
            .expect("the test scripted too few responses")
        {
            Response::Fails(error) => return Err(error),
            Response::Streams(steps) => steps,
            Response::Connects { release, steps } => {
                release.notified().await;
                steps
            }
        };

        let conversation = &mut self.conversation;
        let events = stream::iter(steps)
            .then(|step| async {
                match step {
                    Step::Event(event) => Some(event),
                    Step::Hold(release) => {
                        release.notified().await;
                        None
                    }
                }
            })
            .filter_map(ready)
            .inspect(|event| {
                if let Ok(ModelEvent::ItemCompleted(item)) = event {
                    conversation.push(item.clone());
                }
            })
            .boxed();
        Ok(events)
    }
}
