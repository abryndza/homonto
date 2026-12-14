use std::borrow::Cow;
use std::io::{self, BufRead, Read as _};

/// How much of a file one page may have.
#[derive(Clone, Copy)]
pub(super) struct PageSize {
    pub(super) lines: usize,
    /// A file can have one huge line, which the line limit would let through.
    pub(super) bytes: usize,
}

impl PageSize {
    pub(super) const MAX: Self = Self {
        lines: 2000,
        bytes: 50 * 1024,
    };
}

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
    size: PageSize,
) -> Result<String, ReadError> {
    let page = read_page(file, first_line, size)?;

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

fn read_page(mut file: impl BufRead, first_line: usize, size: PageSize) -> Result<Page, ReadError> {
    go_to_line(&mut file, first_line)?;

    let mut page = Page::starting_at(first_line);
    while let Some(line) = read_line(&mut file, size.bytes)? {
        if page.is_full(size) || !page.has_room_for(&line, size) {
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
fn read_line(file: &mut impl BufRead, max_bytes: usize) -> io::Result<Option<Line>> {
    let mut bytes = Vec::new();
    let with_newline = max_bytes + 1; // the last `\n` doesn't count to the limit
    file.take(with_newline as u64)
        .read_until(b'\n', &mut bytes)?;

    let is_cut = bytes.len() > max_bytes && !bytes.ends_with(b"\n");
    if is_cut {
        cut_to_limit(&mut bytes, max_bytes);
    }
    Ok((!bytes.is_empty()).then_some(Line { bytes, is_cut }))
}

fn cut_to_limit(line: &mut Vec<u8>, max_bytes: usize) {
    line.truncate(max_bytes);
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

    fn is_full(&self, size: PageSize) -> bool {
        self.line_count == size.lines || self.bytes.len() >= size.bytes || self.is_line_cut
    }

    fn has_room_for(&self, line: &Line, size: PageSize) -> bool {
        let text = line.bytes.strip_suffix(b"\n").unwrap_or(&line.bytes);
        self.bytes.is_empty() || (!line.is_cut && self.bytes.len() + text.len() <= size.bytes)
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
            read_lines("fn main() {\n\n}\n".as_bytes(), 1, PageSize::MAX).unwrap(),
            "1: fn main() {\n2: \n3: }\n"
        );
    }

    #[test]
    fn a_page_has_the_asked_lines_and_says_where_the_next_one_starts() {
        let output = read_lines("a\nb\nc\nd\n".as_bytes(), 2, lines(2)).unwrap();

        let (lines, note) = output.split_once('[').unwrap();
        assert_eq!(lines, "2: b\n3: c\n");
        assert!(note.contains("offset 4"), "{note}");
    }

    #[test]
    fn the_last_page_has_no_note() {
        assert_eq!(
            read_lines("a\nb\nc\nd".as_bytes(), 3, lines(2)).unwrap(),
            "3: c\n4: d"
        );
    }

    #[test]
    fn an_empty_file_gives_an_empty_output() {
        assert_eq!(read_lines("".as_bytes(), 1, PageSize::MAX).unwrap(), "");
    }

    #[test]
    fn an_offset_past_the_end_is_an_error_with_the_number_of_lines() {
        let error = read_lines("a\nb\n".as_bytes(), 3, PageSize::MAX).unwrap_err();

        assert!(error.to_string().contains("2 lines"), "{error}");
    }

    #[test]
    fn an_offset_far_past_the_end_is_an_error_with_the_number_of_lines() {
        let error = read_lines("a\nb".as_bytes(), usize::MAX, PageSize::MAX).unwrap_err();

        assert!(error.to_string().contains("2 lines"), "{error}");
    }

    #[test]
    fn a_binary_file_is_an_error() {
        let error = read_lines(b"\x7fELF\x02\0\0".as_slice(), 1, PageSize::MAX).unwrap_err();

        assert!(error.to_string().contains("binary"), "{error}");
    }

    #[test]
    fn bytes_that_are_not_utf8_are_replaced_and_the_note_says_so() {
        let file = b"za\xbf\nport\n"; // `zaż` in ISO-8859-2

        let output = read_lines(file.as_slice(), 1, PageSize::MAX).unwrap();

        let (lines, note) = output.split_once('[').unwrap();
        assert_eq!(lines, "1: za\u{fffd}\n2: port\n");
        assert!(note.contains("not valid UTF-8"), "{note}");
    }

    #[test]
    fn a_page_has_50_kb_of_the_file() {
        let line = "x".repeat(1023) + "\n";

        let output = read_lines(line.repeat(60).as_bytes(), 1, PageSize::MAX).unwrap();

        assert!(output.contains("\n50: x"));
        assert!(!output.contains("\n51: x"));
    }

    #[test]
    fn a_page_ends_before_the_line_that_does_not_fit() {
        let output = read_lines("aaa\nbbb\n".as_bytes(), 1, bytes(6)).unwrap();

        let (lines, note) = output.split_once('[').unwrap();
        assert_eq!(lines, "1: aaa\n");
        assert!(note.contains("offset 2"), "{note}");
    }

    #[test]
    fn a_line_longer_than_a_page_is_cut_between_characters_and_the_next_one_can_be_read() {
        let file = "aąą\nnext\n"; // `ą` takes two bytes, so the limit falls inside the second one

        let output = read_lines(file.as_bytes(), 1, bytes(4)).unwrap();

        let (line, notes) = output.split_once('\n').unwrap();
        assert_eq!(line, "1: aą");
        assert!(notes.contains("line 1 is longer"), "{notes}");
        assert!(notes.contains("offset 2"), "{notes}");
        assert!(!notes.contains("UTF-8"), "{notes}");
        assert_eq!(
            read_lines(file.as_bytes(), 2, bytes(4)).unwrap(),
            "2: next\n"
        );
    }

    #[test]
    fn a_long_line_is_cut_between_characters_also_after_a_wrong_byte() {
        let file = b"\xff\xc4\x85\xc4\x85"; // a wrong byte and `ąą`

        let output = read_lines(file.as_slice(), 1, bytes(4)).unwrap();

        assert!(output.starts_with("1: \u{fffd}ą\n"), "{output}");
    }

    #[test]
    fn a_long_line_after_a_short_one_starts_the_next_page() {
        // `ą` takes two bytes, so `aąą` is cut to three. With the empty line it would then be
        // just at the limit.
        let output = read_lines("\naąą".as_bytes(), 1, bytes(4)).unwrap();

        let (lines, note) = output.split_once('[').unwrap();
        assert_eq!(lines, "1: \n");
        assert!(note.contains("offset 2"), "{note}");
    }

    #[test]
    fn a_long_line_at_the_end_of_the_file_has_no_next_offset() {
        let output = read_lines("xxxxx".as_bytes(), 1, bytes(4)).unwrap();

        assert!(output.contains("line 1 is longer"), "{output}");
        assert!(!output.contains("offset"), "{output}");
    }

    #[test]
    fn a_line_that_fills_the_page_is_whole() {
        let output = read_lines("xxxx\nnext\n".as_bytes(), 1, bytes(4)).unwrap();

        let (lines, note) = output.split_once('[').unwrap();
        assert_eq!(lines, "1: xxxx\n");
        assert!(note.contains("offset 2"), "{note}");
    }

    fn lines(lines: usize) -> PageSize {
        PageSize {
            lines,
            ..PageSize::MAX
        }
    }

    fn bytes(bytes: usize) -> PageSize {
        PageSize {
            bytes,
            ..PageSize::MAX
        }
    }
}
