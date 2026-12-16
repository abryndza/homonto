use std::io::{self, BufRead, BufReader, Read};
use std::ops::Range;
use std::path::Path;

use tokio::fs::{self, File};
use tokio::task;

use crate::tool::ToolError;

/// Whole lines of a file, as they are in it, so not necessarily UTF-8.
pub(super) enum Lines {
    /// The bytes reach the end of the file.
    ToEnd(Vec<u8>),
    /// The file goes on after the bytes, because of the range or of `max_bytes`.
    Cut { bytes: Vec<u8>, next_line: usize },
}

/// Reads the `lines` of a file: the first line is 1, the end of the range is not included. Holds
/// at most `max_bytes` and reads no further than needed to see that the file goes on.
///
/// Only a first line longer than `max_bytes` is cut, between characters, and `next_line` is then
/// the line after it. Anything but a regular file is an error, and is not opened: opening a FIFO
/// can wait forever, and a device can have no end.
pub(super) async fn read_lines(
    path: &Path,
    lines: Range<usize>,
    max_bytes: usize,
) -> Result<Lines, ToolError> {
    let metadata = fs::metadata(path)
        .await
        .map_err(|error| ToolError::file(path, &error))?;
    if !metadata.is_file() {
        return Err(ToolError::Failed(format!(
            "{}: not a regular file",
            path.display()
        )));
    }

    let file = File::open(path)
        .await
        .map_err(|error| ToolError::file(path, &error))?
        .into_std()
        .await;
    task::spawn_blocking(move || read_range(BufReader::new(file), lines, max_bytes))
        .await
        .map_err(io::Error::other)
        .and_then(|read| read)
        .map_err(|error| ToolError::file(path, &error))
}

/// The same as `read_lines`, on any reader.
fn read_range(
    mut reader: impl BufRead,
    lines: Range<usize>,
    max_bytes: usize,
) -> io::Result<Lines> {
    let first_line = lines.start.max(1);
    for _ in 1..first_line {
        if reader.skip_until(b'\n')? == 0 {
            break;
        }
    }

    let mut bytes = Vec::new();
    let mut next_line = first_line;
    while next_line < lines.end {
        let room = max_bytes - bytes.len();
        let line_start = bytes.len();
        // One byte more than fits tells that the line does not.
        (&mut reader)
            .take(room as u64 + 1)
            .read_until(b'\n', &mut bytes)?;
        let line_len = bytes.len() - line_start;

        if line_len > room {
            return Ok(cut_line(bytes, line_start, next_line, max_bytes));
        }
        if line_len == 0 || !bytes.ends_with(b"\n") {
            return Ok(Lines::ToEnd(bytes));
        }
        next_line += 1;
    }

    if reader.fill_buf()?.is_empty() {
        Ok(Lines::ToEnd(bytes))
    } else {
        Ok(Lines::Cut { bytes, next_line })
    }
}

/// The line that starts at `line_start` does not fit. It is left out, unless it is the first one:
/// then its beginning is kept, so that the reader moves forward.
fn cut_line(mut bytes: Vec<u8>, line_start: usize, line: usize, max_bytes: usize) -> Lines {
    if line_start > 0 {
        bytes.truncate(line_start);
        return Lines::Cut {
            bytes,
            next_line: line,
        };
    }

    bytes.truncate(max_bytes);
    // The cut can fall inside a character: `error_len` is `None` only for such an end.
    if let Some(last) = bytes.utf8_chunks().last()
        && str::from_utf8(last.invalid()).is_err_and(|error| error.error_len().is_none())
    {
        let end = bytes.len() - last.invalid().len();
        bytes.truncate(end);
    }
    Lines::Cut {
        bytes,
        next_line: line + 1,
    }
}

/// For a tool that writes the text back, so wrong bytes are an error, not a replacement.
pub(super) fn into_text(path: &Path, bytes: Vec<u8>) -> Result<String, ToolError> {
    String::from_utf8(bytes)
        .map_err(|error| ToolError::file(path, &io::Error::new(io::ErrorKind::InvalidData, error)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_range_decides_where_the_bytes_start_and_end() {
        let file = b"1\n2\n3\n";
        let cases: [Case; 8] = [
            (file, 1..4, b"1\n2\n3\n", None),
            (file, 1..3, b"1\n2\n", Some(3)),
            (file, 2..3, b"2\n", Some(3)),
            (file, 2..usize::MAX, b"2\n3\n", None),
            (file, 4..9, b"", None),
            (file, 99..120, b"", None),
            (b"", 1..99, b"", None),
            (file, 0..2, b"1\n", Some(2)),
        ];

        for (file, lines, bytes, next_line) in cases {
            assert_eq!(
                read(file, lines.clone(), 99),
                (bytes, next_line),
                "{lines:?}"
            );
        }
    }

    #[test]
    fn a_last_line_without_a_line_break_is_a_line() {
        assert_eq!(read(b"1\n2", 1..99, 99), (&b"1\n2"[..], None));
        assert_eq!(read(b"1\n2", 2..3, 99), (&b"2"[..], None));
    }

    #[test]
    fn a_line_that_does_not_fit_in_the_byte_limit_is_left_out() {
        let cases: [(&[u8], &[u8], Option<usize>); 5] = [
            (b"ab\ncd\n", b"ab\ncd\n", None),
            (b"ab\ncd\nef", b"ab\ncd\n", Some(3)),
            (b"a\nbcdef\n", b"a\n", Some(2)),
            (b"ab\ncdef", b"ab\n", Some(2)),
            (b"abcd", b"abcd", None),
        ];

        for (file, bytes, next_line) in cases {
            assert_eq!(read(file, 1..99, 6), (bytes, next_line), "{file:?}");
        }
    }

    #[test]
    fn a_first_line_over_the_byte_limit_is_cut_and_the_reader_goes_on_after_it() {
        let cases: [(&[u8], &[u8]); 4] = [
            (b"abcdefg\nx\n", b"abcde"),
            (b"abcde\nx\n", b"abcde"),
            ("ąąąąą\nx\n".as_bytes(), "ąą".as_bytes()),
            (b"\xff\xffabc\nx\n", b"\xff\xffabc"),
        ];

        for (file, bytes) in cases {
            assert_eq!(read(file, 1..99, 5), (bytes, Some(2)), "{file:?}");
        }
        assert_eq!(read(b"x\nabcdefg\n", 2..99, 5), (&b"abcde"[..], Some(3)));
    }

    #[test]
    fn bytes_that_are_not_utf8_are_not_changed() {
        assert_eq!(read(b"a\xff\n\xfe", 1..99, 99), (&b"a\xff\n\xfe"[..], None));
    }

    /// The bytes and, for a `Cut`, its `next_line`.
    type Read<'a> = (&'a [u8], Option<usize>);
    /// A file, a range, and the bytes and `next_line` expected.
    type Case<'a> = (&'a [u8], Range<usize>, &'a [u8], Option<usize>);

    fn read(file: &[u8], lines: Range<usize>, max_bytes: usize) -> Read<'_> {
        match read_range(file, lines, max_bytes).unwrap() {
            Lines::ToEnd(bytes) => (bytes.leak(), None),
            Lines::Cut { bytes, next_line } => (bytes.leak(), Some(next_line)),
        }
    }
}
