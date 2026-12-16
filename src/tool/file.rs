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
fn read_range(mut reader: impl BufRead, lines: Range<usize>, max_bytes: usize) -> io::Result<Lines> {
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
        if !bytes.ends_with(b"\n") {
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
        return Lines::Cut { bytes, next_line: line };
    }

    bytes.truncate(max_bytes);
    // The cut can fall inside a character: `error_len` is `None` only for such an end.
    if let Some(last) = bytes.utf8_chunks().last()
        && str::from_utf8(last.invalid()).is_err_and(|error| error.error_len().is_none())
    {
        bytes.truncate(bytes.len() - last.invalid().len());
    }
    Lines::Cut { bytes, next_line: line + 1 }
}

impl ToolError {
    pub(super) fn file(path: &Path, error: &io::Error) -> Self {
        Self::Failed(format!("{}: {}", path.display(), error.kind()))
    }

    /// The text of a file is written back, so wrong bytes are an error, not a replacement.
    pub(super) fn utf8(path: &Path, bytes: Vec<u8>) -> Result<String, Self> {
        String::from_utf8(bytes)
            .map_err(|error| Self::file(path, &io::Error::new(io::ErrorKind::InvalidData, error)))
    }
}
