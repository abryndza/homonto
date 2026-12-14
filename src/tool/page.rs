use std::borrow::Cow;
use std::io::{self, BufRead, Read as _};

pub(super) const MAX_LINES: usize = 2000;
/// A file can have one huge line, which the line limit would let through.
const MAX_BYTES: usize = 50 * 1024;

#[derive(Debug, thiserror::Error)]
pub(super) enum ReadError {
    #[error("{}", .0.kind())]
    Io(#[from] io::Error),

    #[error("not a regular file")]
    NotAFile,

    #[error("binary file")]
    Binary,

    #[error("offset {offset} is past the end, the file has {lines} lines")]
    PastEnd { offset: usize, lines: usize },
}

pub(super) fn read_lines(
    file: impl BufRead,
    first_line: usize,
    limit: usize,
) -> Result<String, ReadError> {
    let page = read_page(file, first_line, limit)?;

    if page.bytes.contains(&0) {
        return Err(ReadError::Binary);
    }
    Ok(page.to_output())
}

/// The bytes stay as they are in the file: a line that is not UTF-8 is still a line.
struct Page {
    first_line: usize,
    line_count: usize,
    bytes: Vec<u8>,
    /// A line too long for a page is cut and has the page for itself.
    is_line_cut: bool,
    /// `None` when the page reaches the end of the file.
    next_line: Option<usize>,
}

struct Line {
    bytes: Vec<u8>,
    is_cut: bool,
}

fn read_page(mut file: impl BufRead, first_line: usize, limit: usize) -> Result<Page, ReadError> {
    go_to_line(&mut file, first_line)?;

    let mut page = Page::starting_at(first_line);
    while let Some(line) = read_line(&mut file)? {
        if page.is_full(limit) || !page.has_room_for(&line) {
            page.next_line = Some(page.first_line + page.line_count);
            break;
        }
        if line.is_cut {
            file.skip_until(b'\n')?;
        }
        page.push(line);
    }
    Ok(page)
}

fn go_to_line(file: &mut impl BufRead, number: usize) -> Result<(), ReadError> {
    let skipped = skip_lines(file, number - 1)?;

    if number > 1 && file.fill_buf()?.is_empty() {
        return Err(ReadError::PastEnd {
            offset: number,
            lines: skipped,
        });
    }
    Ok(())
}

/// Returns how many lines it skipped: fewer than `count` when the file ends first.
fn skip_lines(file: &mut impl BufRead, count: usize) -> io::Result<usize> {
    for skipped in 0..count {
        if file.skip_until(b'\n')? == 0 {
            return Ok(skipped);
        }
    }
    Ok(count)
}

/// Returns `None` at the end of the file. Of a line too long for a page it reads only the part that
/// fits, so a huge line never gets into memory.
fn read_line(file: &mut impl BufRead) -> io::Result<Option<Line>> {
    let mut bytes = Vec::new();
    let with_newline = MAX_BYTES + 1; // the last `\n` doesn't count to the limit
    file.take(with_newline as u64)
        .read_until(b'\n', &mut bytes)?;

    let is_cut = bytes.len() > MAX_BYTES && !bytes.ends_with(b"\n");
    if is_cut {
        cut_to_limit(&mut bytes);
    }
    Ok((!bytes.is_empty()).then_some(Line { bytes, is_cut }))
}

fn cut_to_limit(line: &mut Vec<u8>) {
    line.truncate(MAX_BYTES);
    // The limit can fall inside a character: `error_len` is `None` only for such an end.
    let end = line
        .utf8_chunks()
        .last()
        .map_or(&[][..], |chunk| chunk.invalid());
    if let Err(error) = str::from_utf8(end)
        && error.error_len().is_none()
    {
        line.truncate(line.len() - end.len());
    }
}

impl Page {
    fn starting_at(first_line: usize) -> Self {
        Self {
            first_line,
            line_count: 0,
            bytes: Vec::new(),
            is_line_cut: false,
            next_line: None,
        }
    }

    fn is_full(&self, limit: usize) -> bool {
        self.line_count == limit || self.bytes.len() >= MAX_BYTES || self.is_line_cut
    }

    fn has_room_for(&self, line: &Line) -> bool {
        let text = line.bytes.strip_suffix(b"\n").unwrap_or(&line.bytes);
        self.bytes.is_empty() || (!line.is_cut && self.bytes.len() + text.len() <= MAX_BYTES)
    }

    fn push(&mut self, line: Line) {
        self.bytes.extend(line.bytes);
        self.line_count += 1;
        self.is_line_cut = line.is_cut;
    }

    fn to_output(&self) -> String {
        let text = String::from_utf8_lossy(&self.bytes);

        let mut output = String::with_capacity(text.len());
        for (number, line) in (self.first_line..).zip(text.split_inclusive('\n')) {
            output.push_str(&number.to_string());
            output.push_str(": ");
            output.push_str(line);
        }

        // `from_utf8_lossy` makes a new text only when it had to replace something.
        if matches!(text, Cow::Owned(_)) {
            push_note(
                &mut output,
                "the file is not valid UTF-8, \u{fffd} replaces the wrong bytes",
            );
        }
        if self.is_line_cut {
            let note = format!("line {} is longer than 50 KB and was cut", self.first_line);
            push_note(&mut output, &note);
        }
        if let Some(line) = self.next_line {
            let note = format!("the file goes on, read it from offset {line}");
            push_note(&mut output, &note);
        }
        output
    }
}

fn push_note(output: &mut String, note: &str) {
    if !output.ends_with('\n') {
        output.push('\n');
    }
    output.push('[');
    output.push_str(note);
    output.push(']');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_has_its_number() {
        assert_eq!(
            read_lines("fn main() {\n\n}\n".as_bytes(), 1, MAX_LINES).unwrap(),
            "1: fn main() {\n2: \n3: }\n"
        );
    }

    #[test]
    fn a_page_has_the_asked_lines_and_says_where_the_next_one_starts() {
        let output = read_lines("a\nb\nc\nd\n".as_bytes(), 2, 2).unwrap();

        let (lines, note) = output.split_once('[').unwrap();
        assert_eq!(lines, "2: b\n3: c\n");
        assert!(note.contains("offset 4"), "{note}");
    }

    #[test]
    fn the_last_page_has_no_note() {
        assert_eq!(
            read_lines("a\nb\nc\nd".as_bytes(), 3, 2).unwrap(),
            "3: c\n4: d"
        );
    }

    #[test]
    fn an_empty_file_gives_an_empty_output() {
        assert_eq!(read_lines("".as_bytes(), 1, MAX_LINES).unwrap(), "");
    }

    #[test]
    fn an_offset_past_the_end_is_an_error_with_the_number_of_lines() {
        let error = read_lines("a\nb\n".as_bytes(), 3, MAX_LINES).unwrap_err();

        assert!(error.to_string().contains("2 lines"), "{error}");
    }

    #[test]
    fn an_offset_far_past_the_end_is_an_error_with_the_number_of_lines() {
        let error = read_lines("a\nb".as_bytes(), usize::MAX, MAX_LINES).unwrap_err();

        assert!(error.to_string().contains("2 lines"), "{error}");
    }

    #[test]
    fn a_binary_file_is_an_error() {
        let error = read_lines(b"\x7fELF\x02\0\0".as_slice(), 1, MAX_LINES).unwrap_err();

        assert!(error.to_string().contains("binary"), "{error}");
    }

    #[test]
    fn bytes_that_are_not_utf8_are_replaced_and_the_note_says_so() {
        let file = b"za\xbf\nport\n"; // `zaż` in ISO-8859-2

        let output = read_lines(file.as_slice(), 1, MAX_LINES).unwrap();

        let (lines, note) = output.split_once('[').unwrap();
        assert_eq!(lines, "1: za\u{fffd}\n2: port\n");
        assert!(note.contains("not valid UTF-8"), "{note}");
    }

    #[test]
    fn a_page_has_50_kb_of_the_file() {
        let line = "x".repeat(1023) + "\n";

        let output = read_lines(line.repeat(60).as_bytes(), 1, MAX_LINES).unwrap();

        assert!(output.contains("\n50: x"));
        assert!(!output.contains("\n51: x"));
    }

    #[test]
    fn a_page_ends_before_the_line_that_does_not_fit() {
        let line = "x".repeat(MAX_BYTES / 2) + "\n"; // two of them are just over the limit

        let output = read_lines(line.repeat(3).as_bytes(), 1, MAX_LINES).unwrap();

        let (lines, note) = output.split_once('[').unwrap();
        assert_eq!(lines, format!("1: {line}"));
        assert!(note.contains("offset 2"), "{note}");
    }

    #[test]
    fn a_line_longer_than_a_page_is_cut_between_characters_and_the_next_one_can_be_read() {
        // `ą` takes two bytes, so after the `a` the byte limit falls inside one.
        let file = format!("a{}\nnext\n", "ą".repeat(MAX_BYTES));

        let output = read_lines(file.as_bytes(), 1, MAX_LINES).unwrap();

        let (line, notes) = output.split_once('\n').unwrap();
        assert_eq!(line, format!("1: a{}", "ą".repeat(MAX_BYTES / 2 - 1)));
        assert!(notes.contains("line 1 is longer"), "{notes}");
        assert!(notes.contains("offset 2"), "{notes}");
        assert!(!notes.contains("UTF-8"), "{notes}");
        assert_eq!(
            read_lines(file.as_bytes(), 2, MAX_LINES).unwrap(),
            "2: next\n"
        );
    }

    #[test]
    fn a_long_line_is_cut_between_characters_also_after_a_wrong_byte() {
        // `ą` takes two bytes, so after the wrong one the byte limit falls inside one.
        let mut file = b"\xff".to_vec();
        file.extend("ą".repeat(MAX_BYTES).bytes());

        let output = read_lines(file.as_slice(), 1, MAX_LINES).unwrap();

        let (line, _) = output.split_once('\n').unwrap();
        assert!(line.ends_with('ą'));
        assert_eq!(line.matches('\u{fffd}').count(), 1);
    }

    #[test]
    fn a_long_line_after_a_short_one_starts_the_next_page() {
        // `ą` takes two bytes, so the long line is cut to one byte less than the limit. With the
        // empty line it would then be just at the limit.
        let file = format!("\na{}", "ą".repeat(MAX_BYTES));

        let output = read_lines(file.as_bytes(), 1, MAX_LINES).unwrap();

        let (lines, note) = output.split_once('[').unwrap();
        assert_eq!(lines, "1: \n");
        assert!(note.contains("offset 2"), "{note}");
    }

    #[test]
    fn a_long_line_at_the_end_of_the_file_has_no_next_offset() {
        let file = "x".repeat(MAX_BYTES + 1);

        let output = read_lines(file.as_bytes(), 1, MAX_LINES).unwrap();

        assert!(output.contains("line 1 is longer"), "{output}");
        assert!(!output.contains("offset"), "{output}");
    }

    #[test]
    fn a_line_that_fills_the_page_is_whole() {
        let line = "x".repeat(MAX_BYTES) + "\n";

        let output = read_lines((line.clone() + "next\n").as_bytes(), 1, MAX_LINES).unwrap();

        let (lines, note) = output.split_once('[').unwrap();
        assert_eq!(lines, format!("1: {line}"));
        assert!(note.contains("offset 2"), "{note}");
    }
}
