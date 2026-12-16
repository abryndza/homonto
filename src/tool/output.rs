use std::io;
use std::mem::take;

use crate::tool::ToolOutput;
use crate::tool::saved_file::SavedFile;

pub(super) const MAX_LINES: usize = 2000;
/// A text can have one huge line, which the line limit would let through.
pub(super) const MAX_BYTES: usize = 50 * 1024;

/// What a tool writes while it runs. Only the beginning goes to the model. When the text is
/// longer than the limit, the whole of it goes to a file.
#[derive(Default)]
pub struct Output {
    start: Start,
    saved: Saved,
    notes: Vec<String>,
}

#[derive(Default)]
enum Saved {
    /// The text fits, so far.
    #[default]
    Nothing,
    File(SavedFile),
    /// The call ended while the file was being created.
    Interrupted,
    Failed(io::ErrorKind),
}

impl Output {
    /// Never fails: when the text can't be saved, `finish` tells the model so. The same when the
    /// call runs out of time and this future is dropped before the text is in the file.
    pub async fn push(&mut self, text: &[u8]) {
        let rest = self.start.push(text);
        if !rest.is_empty() {
            self.save(rest).await;
        }
    }

    /// Reaches the model even when the text is cut.
    pub fn note(&mut self, note: String) {
        self.notes.push(note);
    }

    pub async fn finish(mut self) -> ToolOutput {
        let mut notes = self.saving_notes().await;
        notes.append(&mut self.notes);

        let is_cut = self.start.is_full();
        let text = text_of(self.start.bytes, is_cut);
        ToolOutput(with_notes(text, &notes))
    }

    /// The text so far goes to the file together with `rest`, the first time there is some.
    async fn save(&mut self, rest: &[u8]) {
        if matches!(self.saved, Saved::Nothing) {
            // Stays when this future is dropped before the file is there.
            self.saved = Saved::Interrupted;
            self.saved = match SavedFile::create().await {
                Ok(file) => Saved::File(file),
                Err(error) => Saved::Failed(error.kind()),
            };
            if let Saved::File(file) = &mut self.saved {
                file.append(self.start.bytes()).await;
            }
        }

        if let Saved::File(file) = &mut self.saved {
            file.append(rest).await;
        }
    }

    async fn saving_notes(&mut self) -> Vec<String> {
        match take(&mut self.saved) {
            Saved::Nothing => Vec::new(),
            Saved::File(file) => file.finish().await,
            Saved::Interrupted => {
                vec!["cut: the full output was not saved, the call ended first".to_owned()]
            }
            Saved::Failed(kind) => vec![format!("cut: the full output could not be saved: {kind}")],
        }
    }
}

/// The part of the text that fits in the limit. It only counts and cuts, so it needs no files.
#[derive(Default)]
struct Start {
    bytes: Vec<u8>,
    /// Lines that end in the bytes.
    lines: usize,
    is_full: bool,
}

impl Start {
    /// Returns what didn't fit.
    #[expect(
        clippy::naive_bytecount,
        reason = "a dependency is not worth it for counting in at most 50 KB"
    )]
    fn push<'a>(&mut self, chunk: &'a [u8]) -> &'a [u8] {
        if self.is_full {
            return chunk;
        }

        let lines_end: usize = chunk
            .split_inclusive(|byte| *byte == b'\n')
            .take(MAX_LINES - self.lines)
            .map(<[u8]>::len)
            .sum();
        let (fits, rest) = chunk.split_at(lines_end.min(MAX_BYTES - self.bytes.len()));

        self.bytes.extend_from_slice(fits);
        self.lines += fits.iter().filter(|byte| **byte == b'\n').count();
        self.is_full = !rest.is_empty();
        rest
    }

    fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    fn is_full(&self) -> bool {
        self.is_full
    }
}

/// A chunk can end inside a character and a tool can write bytes that are not UTF-8. When the
/// text is cut, the cut can split a character: it is left out, not shown as a wrong one.
fn text_of(mut bytes: Vec<u8>, is_cut: bool) -> String {
    if is_cut {
        bytes.truncate(without_split_character(&bytes).len());
    }
    // Valid UTF-8 is the usual case: it reuses the bytes instead of copying them.
    String::from_utf8(bytes)
        .unwrap_or_else(|error| String::from_utf8_lossy(error.as_bytes()).into_owned())
}

fn without_split_character(bytes: &[u8]) -> &[u8] {
    let Some(last) = bytes.utf8_chunks().last() else {
        return bytes;
    };
    // Only the end of the whole text can be a character that has not ended.
    let invalid = last.invalid();
    if str::from_utf8(invalid).is_err_and(|error| error.error_len().is_none()) {
        bytes.split_at(bytes.len() - invalid.len()).0
    } else {
        bytes
    }
}

/// Each note on a line of its own, in square brackets.
fn with_notes(mut text: String, notes: &[String]) -> String {
    for note in notes {
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push('[');
        text.push_str(note);
        text.push(']');
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_at_the_line_limit_fits() {
        let text = "line\n".repeat(MAX_LINES);

        let (start, rest) = pushed(&text);

        assert_eq!(start, text.as_bytes());
        assert_eq!(rest, b"");
    }

    #[test]
    fn the_line_over_the_limit_does_not_fit() {
        let text = "line\n".repeat(MAX_LINES) + "one more";

        let (start, rest) = pushed(&text);

        assert_eq!(start, "line\n".repeat(MAX_LINES).as_bytes());
        assert_eq!(rest, b"one more");
    }

    #[test]
    fn a_last_line_without_a_line_break_still_counts_as_a_line() {
        let text = "line\n".repeat(MAX_LINES - 1) + "last";

        let (start, rest) = pushed(&text);

        assert_eq!(start, text.as_bytes());
        assert_eq!(rest, b"");
    }

    #[test]
    fn a_text_at_the_byte_limit_fits() {
        let text = "a".repeat(MAX_BYTES);

        let (start, rest) = pushed(&text);

        assert_eq!(start.len(), MAX_BYTES);
        assert_eq!(rest, b"");
    }

    #[test]
    fn the_byte_over_the_limit_does_not_fit() {
        let text = "a".repeat(MAX_BYTES) + "bc";

        let (start, rest) = pushed(&text);

        assert_eq!(start.len(), MAX_BYTES);
        assert_eq!(rest, b"bc");
    }

    #[test]
    fn lines_are_counted_over_many_chunks() {
        let mut start = Start::default();

        for _ in 0..MAX_LINES - 1 {
            assert_eq!(start.push(b"line\n"), b"");
        }
        // Only the first line of this chunk is the last one that fits.
        let rest = start.push(b"line\nover\n");

        assert_eq!(rest, b"over\n");
    }

    #[test]
    fn a_line_split_between_chunks_is_one_line() {
        let mut start = Start::default();

        for _ in 0..MAX_LINES {
            assert_eq!(start.push(b"li"), b"");
            assert_eq!(start.push(b"ne\n"), b"");
        }

        assert_eq!(start.bytes(), "line\n".repeat(MAX_LINES).as_bytes());
    }

    #[test]
    fn bytes_are_counted_over_many_chunks() {
        let mut start = Start::default();

        assert_eq!(start.push(&vec![b'a'; MAX_BYTES - 1]), b"");
        let rest = start.push(b"bc");

        assert_eq!(rest, b"c");
        assert_eq!(start.bytes().last(), Some(&b'b'));
    }

    #[test]
    fn once_the_limit_is_passed_everything_is_over() {
        let mut start = Start::default();
        start.push(&vec![b'a'; MAX_BYTES + 1]);

        assert_eq!(start.push(b"x"), b"x");
        assert!(start.is_full());
    }

    #[test]
    fn a_text_that_fits_is_not_full() {
        let mut start = Start::default();

        start.push(b"text");

        assert!(!start.is_full());
    }

    #[test]
    fn a_character_split_by_the_cut_is_left_out() {
        // `ą` takes two bytes: the cut leaves only the first.
        let bytes = [b"a".as_slice(), &[0xc4]].concat();

        assert_eq!(text_of(bytes, true), "a");
    }

    #[test]
    fn a_character_that_ends_the_text_without_a_cut_is_a_wrong_one() {
        let bytes = [b"a".as_slice(), &[0xc4]].concat();

        assert_eq!(text_of(bytes, false), "a\u{fffd}");
    }

    #[test]
    fn bytes_that_are_not_utf8_become_the_replacement_character_also_when_cut() {
        let bytes = b"a\xffb".to_vec();

        assert_eq!(text_of(bytes, true), "a\u{fffd}b");
    }

    #[test]
    fn a_whole_character_at_the_cut_stays() {
        assert_eq!(text_of("aą".as_bytes().to_vec(), true), "aą");
    }

    #[test]
    fn each_note_is_on_a_line_of_its_own() {
        let notes = ["first".to_owned(), "second".to_owned()];

        assert_eq!(
            with_notes("text".to_owned(), &notes),
            "text\n[first]\n[second]"
        );
    }

    #[test]
    fn a_text_that_ends_with_a_line_break_gets_no_empty_line_before_a_note() {
        let notes = ["note".to_owned()];

        assert_eq!(with_notes("text\n".to_owned(), &notes), "text\n[note]");
    }

    #[test]
    fn a_note_alone_is_the_whole_text() {
        assert_eq!(with_notes(String::new(), &["note".to_owned()]), "[note]");
    }

    fn pushed(text: &str) -> (Vec<u8>, Vec<u8>) {
        let mut start = Start::default();
        let rest = start.push(text.as_bytes()).to_vec();
        (start.bytes().to_vec(), rest)
    }
}
