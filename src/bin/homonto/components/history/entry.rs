/// One thing the history shows below the banner.
pub(super) enum Entry {
    UserMessage(String),
    /// Grows while the response streams.
    AssistantMessage(String),
    Error(String),
    Cancelled,
}
