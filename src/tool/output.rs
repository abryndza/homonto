use crate::tool::ToolOutput;

pub(super) const MAX_LINES: usize = 2000;
/// A text can have one huge line, which the line limit would let through.
pub(super) const MAX_BYTES: usize = 50 * 1024;

/// What a tool writes while it runs. Only the beginning, up to the limits, goes to the model.
#[derive(Default)]
pub struct Output {
    bytes: Vec<u8>,
    /// Lines that end in the bytes.
    lines: usize,
    is_cut: bool,
    notes: Vec<String>,
}

impl Output {
    #[expect(
        clippy::naive_bytecount,
        reason = "a dependency is not worth it for counting in at most 50 KB"
    )]
    pub fn push(&mut self, text: &[u8]) {
        if self.is_cut {
            return;
        }

        let lines_end: usize = text
            .split_inclusive(|byte| *byte == b'\n')
            .take(MAX_LINES - self.lines)
            .map(<[u8]>::len)
            .sum();
        let (fits, rest) = text.split_at(lines_end.min(MAX_BYTES - self.bytes.len()));

        self.bytes.extend_from_slice(fits);
        self.lines += fits.iter().filter(|byte| **byte == b'\n').count();
        self.is_cut = !rest.is_empty();
    }

    /// Reaches the model even when the text is cut.
    pub fn note(&mut self, note: String) {
        self.notes.push(note);
    }

    /// Each note goes on a line of its own, in square brackets.
    pub fn finish(mut self) -> ToolOutput {
        if self.is_cut {
            self.leave_out_split_character();
            let limits = format!("{MAX_LINES} lines or {} KB", MAX_BYTES / 1024);
            self.notes
                .insert(0, format!("cut: the output is longer than {limits}"));
        }

        let mut text = String::from_utf8_lossy(&self.bytes).into_owned();
        for note in &self.notes {
            if !text.is_empty() && !text.ends_with('\n') {
                text.push('\n');
            }
            text.push('[');
            text.push_str(note);
            text.push(']');
        }
        ToolOutput(text)
    }

    /// The byte limit can fall inside a character: `error_len` is `None` only for such an end.
    fn leave_out_split_character(&mut self) {
        if let Err(error) = str::from_utf8(&self.bytes)
            && error.error_len().is_none()
        {
            self.bytes.truncate(error.valid_up_to());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CUT: &str = "[cut: the output is longer than 2000 lines or 50 KB]";

    #[test]
    fn a_text_within_the_limits_is_whole() {
        for text in [
            String::new(),
            "line\n".repeat(MAX_LINES),
            "line\n".repeat(MAX_LINES - 1) + "last",
            "a".repeat(MAX_BYTES),
        ] {
            assert_eq!(finished(&[text.as_bytes()]), text);
        }
    }

    #[test]
    fn a_text_over_a_limit_gives_its_beginning_and_a_note() {
        let lines = "line\n".repeat(MAX_LINES);
        assert_eq!(finished(&[lines.as_bytes(), b"over", b"more"]), lines + CUT);

        let bytes = "a".repeat(MAX_BYTES);
        assert_eq!(
            finished(&[bytes.as_bytes(), b"b"]),
            format!("{bytes}\n{CUT}")
        );
    }

    #[test]
    fn the_limits_count_over_all_the_chunks() {
        let chunks = [b"li".as_slice(), b"ne\n"].repeat(MAX_LINES + 1);

        assert_eq!(finished(&chunks), "line\n".repeat(MAX_LINES) + CUT);
    }

    #[test]
    fn a_character_split_by_the_cut_is_left_out() {
        // `ą` takes two bytes: the limit falls between them.
        let start = "a".repeat(MAX_BYTES - 1);

        assert_eq!(
            finished(&[start.as_bytes(), "ą".as_bytes()]),
            format!("{start}\n{CUT}")
        );
    }

    #[test]
    fn bytes_that_are_not_utf8_are_replaced() {
        assert_eq!(finished(&[b"a\xffb\xc4"]), "a\u{fffd}b\u{fffd}");
    }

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

    fn finished(chunks: &[&[u8]]) -> String {
        let mut output = Output::default();
        for chunk in chunks {
            output.push(chunk);
        }
        output.finish().0
    }
}
