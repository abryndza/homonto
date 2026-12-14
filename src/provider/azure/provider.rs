use std::error::Error;
use std::time::Duration;

use async_trait::async_trait;
use futures_util::StreamExt;
use futures_util::stream;
use tokio::time::timeout;

use crate::provider::azure::AzureConfig;
use crate::provider::azure::api::Tool;
use crate::provider::azure::conversation::AzureConversation;
use crate::provider::azure::error::{http_error, retry_after};
use crate::provider::azure::events::map_event;
use crate::provider::azure::request::request_body;
use crate::provider::{
    ConversationItem, Effort, Input, ModelEvent, ModelEvents, Provider, ProviderError, ToolSpec,
};
use crate::sse::SseParser;

/// How long the model may send nothing before the response fails with `Timeout`.
const IDLE_TIMEOUT: Duration = Duration::from_secs(300);

pub struct AzureProvider {
    client: reqwest::Client,
    config: AzureConfig,
    system_prompt: String,
    tools: Vec<Tool>,
    conversation: AzureConversation,
}

impl AzureProvider {
    /// `client` is shared by every provider, so they reuse its open connections.
    pub fn new(
        client: reqwest::Client,
        config: AzureConfig,
        system_prompt: String,
        tools: Vec<ToolSpec>,
        history: &[ConversationItem],
    ) -> Self {
        Self {
            client,
            config,
            system_prompt,
            tools: tools.into_iter().map(Tool::from).collect(),
            conversation: AzureConversation::from_history(history),
        }
    }
}

#[async_trait]
impl Provider for AzureProvider {
    fn push(&mut self, input: Input) {
        self.conversation.push(input);
    }

    async fn stream<'a>(
        &'a mut self,
        model: &str,
        effort: Effort,
    ) -> Result<ModelEvents<'a>, ProviderError> {
        let request = self
            .client
            .post(self.config.responses_url().clone())
            .header("api-key", self.config.api_key())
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
    conversation: &'a mut AzureConversation,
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
