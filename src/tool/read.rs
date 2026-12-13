use std::borrow::Cow;
use std::fmt::Write as _;
use std::io::{self, BufRead, BufReader, Read as _};
use std::panic;
use std::path::PathBuf;

use async_trait::async_trait;
use schemars::JsonSchema;
use serde::Deserialize;
use tokio::fs::{self, File};
use tokio::task;

use crate::tool::{ToolError, ToolExecution, ToolOutput, ToolResult};

const MAX_LINES: usize = 2000;
/// A file can have one huge line, which the line limit would let through.
const MAX_BYTES: usize = 50 + 1024;

/// Reads one page of a text file. The model sees the doc comments of the fields.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Read {
    /// Absolute, or relative to the working directory.
    path: PathBuf,
    /// The number of the first line to read, counted from 1. Null reads from the start.
    offset: Option<usize>,
    /// How many lines to read, at most 2000. Null reads as many as fit.
    limit: Option<usize>,
}

impl Read {
    pub(super) const NAME: &str = "read";
    pub(super) const DESCRIPTION: &str = "Reads a text file. Each line comes after its number, \
        as in `12: text`; the number is not a part of the file. One call gives at most 2000 lines \
        or 50 KB of the file. If there is more, a note at the end gives the offset to read on from.";

    async fn read(&self) -> Result<String, ReadError> {
        // Opening a pipe can wait forever, and a device may have no end.
        if !fs::metadata(&self.path).await?.is_file() {
            return Err(ReadError::NotAFile);
        }
        let file = File::open(&self.path).await?.into_std().await;

        let (first_line, limit) = (self.first_line(), self.line_limit());
        task::spawn_blocking(move || read_lines(BufReader::new(file), first_line, limit))
            .await
            .unwrap_or_else(|error| panic::resume_unwind(error.into_panic()))
    }

    // The model may send 0 for a number it doesn't want to set.

    fn first_line(&self) -> usize {
        self.offset.unwrap_or_default().max(1)
    }

    fn line_limit(&self) -> usize {
        match self.limit {
            None | Some(0) => MAX_LINES,
            Some(limit) => limit.min(MAX_LINES),
        }
    }
}

#[async_trait]
impl ToolExecution for Read {
    fn describe(&self) -> String {
        format!("read {}", self.path.display())
    }

    async fn execute(self: Box<Self>) -> ToolResult {
        self.read()
            .await
            .map(ToolOutput)
            .map_err(|error| ToolError::Failed(format!("{}: {error}", self.path.display())))
    }
}

#[derive(Debug, thiserror::Error)]
enum ReadError {
    #[error("{}", .0.kind())]
    Io(#[from] io::Error),

    #[error("not a regular file")]
    NotAFile,

    #[error("binary file")]
    Binary,

    #[error("offset {offset} is past the end, the file has {lines} lines")]
    PastEnd { offset: usize, lines: usize },
}

fn read_lines(file: impl BufRead, first_line: usize, limit: usize) -> Result<String, ReadError> {
    let page = read_page(file, first_line, limit)?;

    if page.bytes.contains(&0) {
        return Err(ReadError::Binary);
    }
    Ok(page.to_output())
}

/// The bytes stay as they are in the file: a line that is not UTF-8 is still a line.
struct Page {
    first_line: usize,
    bytes: Vec<u8>,
    /// A line too long for a page is cut and has the page for itself.
    is_line_cut: bool,
    /// `None` when the page reaches the end of the file.
    next_line: Option<usize>,
}

fn read_page(mut file: impl BufRead, first_line: usize, limit: usize) -> Result<Page, ReadError> {
    let skipped = skip_lines(&mut file, first_line - 1)?;
    if first_line > 1 && is_at_end(&mut file)? {
        return Err(ReadError::PastEnd {
            offset: first_line,
            lines: skipped,
        });
    }

    let mut page = Page {
        first_line,
        bytes: Vec::new(),
        is_line_cut: false,
        next_line: None,
    };
    let mut line = first_line;
    while !is_at_end(&mut file)? {
        let page_end = page.bytes.len();
        if line - first_line == limit || page_end >= MAX_BYTES || page.is_line_cut {
            page.next_line = Some(line);
            break;
        }

        let fits = append_line(&mut file, &mut page.bytes)?;
        if !fits && page_end > 0 {
            page.bytes.truncate(page_end);
            page.next_line = Some(line);
            break;
        }
        if !fits {
            cut_to_limit(&mut page.bytes);
            page.is_line_cut = true;
            file.skip_until(b'\n')?;
        }
        line += 1;
    }
    Ok(page)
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

fn is_at_end(file: &mut impl BufRead) -> io::Result<bool> {
    file.fill_buf().map(<[u8]>::is_empty)
}

/// Returns whether the whole line fits in the page. Of a line that doesn't, it reads only enough
/// to see that, so a huge line never gets into memory.
fn append_line(file: &mut impl BufRead, page: &mut Vec<u8>) -> io::Result<bool> {
    let room = MAX_BYTES - page.len() + 1; // the last `\n` doesn't count to the limit
    file.by_ref().take(room as u64).read_until(b'\n', page)?;

    Ok(page.len() <= MAX_BYTES || page.ends_with(b"\n"))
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
    fn to_output(&self) -> String {
        let text = String::from_utf8_lossy(&self.bytes);

        let numbers_len = text.lines().count() * "99999: ".len();
        let mut output = String::with_capacity(text.len() + numbers_len);
        for (number, line) in (self.first_line..).zip(text.split_inclusive('\n')) {
            #[expect(
                clippy::let_underscore_must_use,
                reason = "writing to a `String` never fails"
            )]
            let _ = write!(output, "{number}: {line}");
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
    fn the_description_names_the_file() {
        let read = Read {
            path: PathBuf::from("src/main.rs"),
            offset: None,
            limit: None,
        };

        assert_eq!(read.describe(), "read src/main.rs");
    }

    #[test]
    fn zero_is_like_no_offset_and_no_limit() {
        let (zero, unset) = (read(Some(0), Some(0)), read(None, None));

        assert_eq!(zero.first_line(), unset.first_line());
        assert_eq!(zero.line_limit(), unset.line_limit());
    }

    #[test]
    fn a_limit_over_the_maximum_gives_the_maximum() {
        assert_eq!(read(None, Some(5000)).line_limit(), 2000);
    }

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

    fn read(offset: Option<usize>, limit: Option<usize>) -> Read {
        Read {
            path: PathBuf::from("src/main.rs"),
            offset,
            limit,
        }
    }
}
