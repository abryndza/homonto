use crate::tool::ToolOutput;

/// What a tool writes while it runs. `run_tool` owns it, so the text is not lost when the call runs
/// out of time. It has no limit: a tool limits what it reads.
#[derive(Default)]
pub struct Output {
    bytes: Vec<u8>,
    notes: Vec<String>,
}

impl Output {
    /// Bytes, because a chunk can end inside a character.
    pub fn push(&mut self, text: &[u8]) {
        self.bytes.extend_from_slice(text);
    }

    /// Something about the text, e.g. that it was cut. Notes come after the text, each on a line of
    /// its own in square brackets.
    pub fn note(&mut self, note: String) {
        self.notes.push(note);
    }

    pub fn finish(self) -> ToolOutput {
        let mut text = String::from_utf8_lossy(&self.bytes).into_owned();
        for note in self.notes {
            if !text.is_empty() && !text.ends_with('\n') {
                text.push('\n');
            }
            text.push('[');
            text.push_str(&note);
            text.push(']');
        }
        ToolOutput(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_come_after_the_text_each_on_a_line_of_its_own() {
        for (text, expected) in [
            ("text", "text\n[one]\n[two]"),
            ("text\n", "text\n[one]\n[two]"),
            ("", "[one]\n[two]"),
        ] {
            let mut output = Output::default();
            output.note("one".to_owned());
            output.push(text.as_bytes());
            output.note("two".to_owned());

            assert_eq!(output.finish().0, expected);
        }
    }

    #[test]
    fn a_character_split_between_chunks_is_whole() {
        let mut output = Output::default();
        for byte in "ą".as_bytes() {
            output.push(&[*byte]);
        }

        assert_eq!(output.finish().0, "ą");
    }
}
