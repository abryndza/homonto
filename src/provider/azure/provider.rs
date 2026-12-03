use async_trait::async_trait;

use crate::provider::azure::AzureConfig;
use crate::provider::azure::conversation::AzureConversation;
use crate::provider::azure::events::map_event;
use crate::provider::azure::request::request_body;
use crate::provider::{ConversationItem, Effort, Input, ModelEvents, Provider, ProviderError};

#[expect(
    dead_code,
    reason = "stream reads the client and config once it sends the request"
)]
pub(crate) struct AzureProvider {
    client: reqwest::Client,
    config: AzureConfig,
    system_prompt: &'static str,
    conversation: AzureConversation,
}

impl AzureProvider {
    /// `client` is shared by every provider, so they reuse its open connections.
    pub(crate) fn new(
        client: reqwest::Client,
        config: AzureConfig,
        system_prompt: &'static str,
        history: &[ConversationItem],
    ) -> Self {
        Self {
            client,
            config,
            system_prompt,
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
        let _body = request_body(&self.conversation, self.system_prompt, model, effort);
        // Keeps `map_event` used, so the dead_code lint passes until the request is sent (#108).
        // Each SSE event of the response will go through it.
        let _map_event = map_event;
        unimplemented!("send the request to Azure")
    }
}
