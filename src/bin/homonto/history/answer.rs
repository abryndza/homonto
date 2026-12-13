use crate::history::{content::Content, entries::History};

impl History {
    /// Starts an answer, or adds `text` to the one that is streaming.
    pub(crate) fn push_answer_chunk(&mut self, text: String) {
        let streamed = self
            .streamed_answer
            .and_then(|index| self.entries.get_mut(index));
        let Some(Content::Answer(answer)) = streamed else {
            self.streamed_answer = Some(self.entries.len());
            self.entries.push(Content::Answer(text));
            return;
        };

        answer.push_str(&text);
    }

    /// The streamed answer is complete; the next chunk starts a new one.
    pub(crate) fn end_answer(&mut self) {
        self.streamed_answer = None;
    }
}
