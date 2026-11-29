use async_trait::async_trait;

use crate::provider::azure::AzureConfig;
use crate::provider::{ConversationItem, Effort, Input, ModelEvents, Provider, ProviderError};

#[expect(
    dead_code,
    reason = "the fields are read once push and stream are implemented"
)]
pub(crate) struct AzureProvider {
    client: reqwest::Client,
    config: AzureConfig,
    system_prompt: &'static str,
}

impl AzureProvider {
    /// `client` is shared by every provider, so they reuse its open connections.
    pub(crate) fn new(
        client: reqwest::Client,
        config: AzureConfig,
        system_prompt: &'static str,
        history: &[ConversationItem],
    ) -> Self {
        let _ = history;
        Self {
            client,
            config,
            system_prompt,
        }
    }
}

#[async_trait]
impl Provider for AzureProvider {
    fn push(&mut self, input: Input) {
        let _ = input;
        unimplemented!("push to the Azure conversation")
    }

    async fn stream<'a>(
        &'a mut self,
        model: &str,
        effort: Effort,
    ) -> Result<ModelEvents<'a>, ProviderError> {
        let _ = (model, effort);
        unimplemented!("stream a response from Azure")
    }
}
