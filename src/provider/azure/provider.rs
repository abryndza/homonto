use async_trait::async_trait;

use crate::provider::azure::AzureConfig;
use crate::provider::azure::conversation::Conversation;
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
    conversation: Conversation,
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
            conversation: Conversation::from_history(history),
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
        unimplemented!("send the request to Azure")
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn new_turns_the_history_into_input_items() {
        let provider = provider(&[ConversationItem::User {
            text: "Hi".to_owned(),
        }]);

        assert_eq!(sent(&provider), json!([{"role": "user", "content": "Hi"}]));
    }

    #[test]
    fn push_turns_the_input_into_an_input_item() {
        let mut provider = provider(&[]);

        provider.push(Input::UserMessage("Hi".to_owned()));

        assert_eq!(sent(&provider), json!([{"role": "user", "content": "Hi"}]));
    }

    fn provider(history: &[ConversationItem]) -> AzureProvider {
        let config =
            AzureConfig::new("https://example.openai.azure.com", "key".to_owned()).unwrap();

        AzureProvider::new(reqwest::Client::new(), config, "Be brief.", history)
    }

    fn sent(provider: &AzureProvider) -> serde_json::Value {
        serde_json::to_value(provider.conversation.items()).unwrap()
    }
}
