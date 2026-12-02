use crate::provider::azure::conversation::AzureConversation;
use crate::provider::{ModelEvent, ProviderError};

/// Maps the data of one SSE event to what the caller sees. Completed items go into the
/// conversation before their event is returned. Events the caller doesn't need give `None`.
pub(super) fn map_event(
    conversation: &mut AzureConversation,
    data: &str,
) -> Result<Option<ModelEvent>, ProviderError> {
    let _ = (conversation, data);
    Ok(None)
}

#[cfg(test)]
mod tests {
    use fake_azure::{ResponseSteps, Step};

    use super::*;
    use crate::provider::ConversationItem;

    #[test]
    fn text_chunks_join_into_the_completed_message() {
        let mut conversation = AzureConversation::from_history(&[]);

        let events = map_steps(
            &mut conversation,
            ResponseSteps::new().text(["17 × 23", " = 391"]).build(),
        );

        assert_eq!(
            events.get(..3),
            Some(
                [
                    ModelEvent::TextChunk("17 × 23".to_owned()),
                    ModelEvent::TextChunk(" = 391".to_owned()),
                    ModelEvent::ItemCompleted(ConversationItem::Assistant {
                        text: "17 × 23 = 391".to_owned()
                    }),
                ]
                .as_slice()
            )
        );
    }

    /// The events of a whole response, without the skipped ones.
    fn map_steps(conversation: &mut AzureConversation, steps: Vec<Step>) -> Vec<ModelEvent> {
        steps
            .into_iter()
            .filter_map(|step| match step {
                Step::Event {
                    data: Some(data), ..
                } => map_event(conversation, &data).unwrap(),
                other => panic!("ResponseSteps gave a step without data: {other:?}"),
            })
            .collect()
    }
}
