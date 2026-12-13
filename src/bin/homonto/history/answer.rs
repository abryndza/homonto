use crate::history::{content::Content, entries::History};

impl History {
    /// Starts an answer, or adds `text` to the one that is streaming.
    pub(crate) fn push_answer_chunk(&mut self, text: String) {
        let streamed = self
            .streamed_answer
            .and_then(|index| self.entries.get_mut(index));
        let Some(entry) = streamed else {
            self.streamed_answer = Some(self.entries.len());
            self.push(Content::Answer(text));
            return;
        };

        if let Content::Answer(answer) = &mut entry.content {
            answer.push_str(&text);
        }
        let line_count = entry.content.line_count(&self.banner, self.width);
        self.rows = self.rows - entry.line_count + line_count;
        entry.line_count = line_count;
    }

    /// The streamed answer is complete; the next chunk starts a new one.
    pub(crate) fn end_answer(&mut self) {
        self.streamed_answer = None;
    }
}
