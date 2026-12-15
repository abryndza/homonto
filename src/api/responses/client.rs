use std::error::Error;
use std::time::Duration;

use async_trait::async_trait;
use futures_util::StreamExt;
use futures_util::stream;
use tokio::time::timeout;

use crate::api::Endpoint;
use crate::api::responses::api::Tool;
use crate::api::responses::conversation::ResponsesConversation;
use crate::api::responses::error::{http_error, retry_after};
use crate::api::responses::events::map_event;
use crate::api::responses::request::request_body;
use crate::api::{ModelEvents, Provider};
use crate::model::{ConversationItem, Effort, Input, ModelEvent, ProviderError, ToolSpec};
use crate::sse::SseParser;

/// How long the model may send nothing before the response fails with `Timeout`.
const IDLE_TIMEOUT: Duration = Duration::from_secs(300);

pub struct ResponsesClient {
    client: reqwest::Client,
    endpoint: Endpoint,
    system_prompt: String,
    tools: Vec<Tool>,
    conversation: ResponsesConversation,
}

impl ResponsesClient {
    /// `client` is shared by every provider, so they reuse its open connections.
    pub fn new(
        client: reqwest::Client,
        endpoint: Endpoint,
        system_prompt: String,
        tools: Vec<ToolSpec>,
        history: &[ConversationItem],
    ) -> Self {
        Self {
            client,
            endpoint,
            system_prompt,
            tools: tools.into_iter().map(Tool::from).collect(),
            conversation: ResponsesConversation::from_history(history),
        }
    }
}

#[async_trait]
impl Provider for ResponsesClient {
    fn push(&mut self, input: Input) {
        self.conversation.push(input);
    }

    async fn stream<'a>(
        &'a mut self,
        model: &str,
        effort: Effort,
    ) -> Result<ModelEvents<'a>, ProviderError> {
        let request = self.client.post(self.endpoint.url.clone());
        let request = self
            .endpoint
            .auth
            .sign(request)
            .json(&request_body(
                &self.conversation,
                &self.system_prompt,
                &self.tools,
                model,
                effort,
            ))
            .send();
        let response = with_idle_timeout(request).await?.map_err(network_error)?;
        let response = fail_on_http_error(response).await?;

        let reader = EventReader {
            response,
            parser: SseParser::new(),
            conversation: &mut self.conversation,
        };
        // The state is `None` once the stream has ended.
        let events = stream::unfold(Some(reader), |reader| async move {
            let mut reader = reader?;
            let event = reader.next_event().await;
            let ended = matches!(event, Ok(ModelEvent::Completed { .. }) | Err(_));
            Some((event, (!ended).then_some(reader)))
        });
        Ok(events.boxed())
    }
}

struct EventReader<'a> {
    response: reqwest::Response,
    parser: SseParser,
    conversation: &'a mut ResponsesConversation,
}

impl EventReader<'_> {
    async fn next_event(&mut self) -> Result<ModelEvent, ProviderError> {
        loop {
            while let Some(event) = self.parser.next_event() {
                if let Some(event) = map_event(self.conversation, &event.data)? {
                    return Ok(event);
                }
            }
            let chunk = with_idle_timeout(self.response.chunk())
                .await?
                .map_err(network_error)?
                .ok_or(ProviderError::StreamClosed)?;
            self.parser.push(&chunk);
        }
    }
}

async fn fail_on_http_error(
    response: reqwest::Response,
) -> Result<reqwest::Response, ProviderError> {
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }
    let retry_after = retry_after(response.headers());
    let body = response.text().await.map_err(network_error)?;
    Err(http_error(status, retry_after, &body))
}

async fn with_idle_timeout<T>(future: impl Future<Output = T>) -> Result<T, ProviderError> {
    timeout(IDLE_TIMEOUT, future)
        .await
        .map_err(|_elapsed| ProviderError::Timeout)
}

fn network_error(error: impl Error + Send + Sync + 'static) -> ProviderError {
    ProviderError::Network {
        source: Box::new(error),
    }
}
