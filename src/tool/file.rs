use std::io::{self, BufRead, BufReader, ErrorKind};
use std::ops::Range;
use std::path::Path;

use tokio::fs::{self, File};
use tokio::task;

use crate::tool::ToolError;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Lines {
    /// The text reaches the end of the file.
    ToEnd(String),
    /// The file goes on. `next_line` is the first line that is not whole in the text.
    Cut { text: String, next_line: usize },
}

/// Reads the `lines` of a text file, counted from 1, but at most `max_bytes`. Reads no further, so a
/// huge file costs no more than a small one.
pub(super) async fn read_lines(
    path: &Path,
    lines: Range<usize>,
    max_bytes: usize,
) -> Result<Lines, ToolError> {
    let failed = |error| ToolError::file(path, &error);

    // Checked before opening: opening a pipe can wait forever, and a device may have no end.
    if !fs::metadata(path).await.map_err(failed)?.is_file() {
        let message = format!("{}: not a regular file", path.display());
        return Err(ToolError::Failed(message));
    }
    let file = File::open(path).await.map_err(failed)?.into_std().await;

    task::spawn_blocking(move || read_range(BufReader::new(file), lines, max_bytes))
        .await
        .map_err(io::Error::other)
        .flatten()
        .map_err(failed)
}

fn read_range(mut file: impl BufRead, lines: Range<usize>, max_bytes: usize) -> io::Result<Lines> {
    for _ in 1..lines.start {
        if file.skip_until(b'\n')? == 0 {
            break;
        }
    }

    let mut bytes = Vec::new();
    let mut next_line = lines.start;
    let mut within_limit = file.take(max_bytes as u64);
    for _ in lines {
        if within_limit.read_until(b'\n', &mut bytes)? == 0 {
            break;
        }
        if bytes.ends_with(b"\n") {
            next_line += 1;
        }
    }

    if within_limit.into_inner().fill_buf()?.is_empty() {
        return Ok(Lines::ToEnd(decode(bytes)?));
    }
    // The limit can fall inside a character: `error_len` is `None` only for such an end.
    if let Err(error) = str::from_utf8(&bytes)
        && error.error_len().is_none()
    {
        bytes.truncate(error.valid_up_to());
    }
    Ok(Lines::Cut {
        text: decode(bytes)?,
        next_line,
    })
}

fn decode(bytes: Vec<u8>) -> io::Result<String> {
    String::from_utf8(bytes).map_err(|error| io::Error::new(ErrorKind::InvalidData, error))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_range_that_reaches_the_end_of_the_file_is_not_cut() {
        for (file, lines, text) in [
            ("1\n2\n", 1..3, "1\n2\n"),
            ("1\n2", 1..usize::MAX, "1\n2"),
            ("1\n2\n3\n", 3..9, "3\n"),
            ("1\n", 5..9, ""),
            ("", 1..9, ""),
        ] {
            let read = read_range(file.as_bytes(), lines, 99).unwrap();

            assert_eq!(read, Lines::ToEnd(text.to_owned()));
        }
    }

    #[test]
    fn a_cut_text_says_which_line_is_next() {
        for (file, lines, max_bytes, text, next_line) in [
            ("1\n2\n3\n", 1..3, 99, "1\n2\n", 3),
            ("1\n2\n3\n", 2..3, 99, "2\n", 3),
            ("1\n2\n3\n", 1..9, 4, "1\n2\n", 3),
            ("1\n234\n", 1..9, 4, "1\n23", 2),
            ("aąą", 1..9, 4, "aą", 1), // `ą` takes two bytes
        ] {
            let read = read_range(file.as_bytes(), lines, max_bytes).unwrap();

            let text = text.to_owned();
            assert_eq!(read, Lines::Cut { text, next_line });
        }
    }

    #[test]
    fn a_file_exactly_at_the_byte_limit_is_not_cut() {
        let read = read_range("1234".as_bytes(), 1..9, 4).unwrap();

        assert_eq!(read, Lines::ToEnd("1234".to_owned()));
    }

    #[test]
    fn bytes_that_are_not_utf8_are_an_error() {
        for file in [b"a\xffb".as_slice(), b"a\xc4", b"\xff\xff\xff\xff\xff"] {
            let error = read_range(file, 1..9, 4).unwrap_err();

            assert_eq!(error.kind(), ErrorKind::InvalidData);
        }
    }
}
