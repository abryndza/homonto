#[test]
fn library_public_api_is_importable() {
    let _ = harness::conversation::Conversation::default();
    let _ = harness::sse::SseParser::default();
    let _ = harness::provider::openai_responses::OpenAiResponsesProvider::default();
}
