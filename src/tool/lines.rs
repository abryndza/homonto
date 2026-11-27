//! The pure part of `read`: bytes of a file window in, numbered lines and a notice out.

use std::str::{self, Utf8Error};

/// At most this many bytes of a file are shown. About 256 KB keeps one read far from filling
/// the context of the model.
pub(super) const BYTE_LIMIT: usize = 256 * 1024;

/// Numbers the lines of `window`, the bytes of the file after the first `offset` lines.
/// `window` holds at most `BYTE_LIMIT + 1` bytes; the extra byte shows that the file goes on.
/// At most `limit` lines are returned.
pub(super) fn number_lines(
    window: &[u8],
    offset: usize,
    limit: usize,
) -> Result<String, Utf8Error> {
    let cut_by_bytes = window.len() > BYTE_LIMIT;
    let shown_bytes = window.get(..BYTE_LIMIT).unwrap_or(window);

    let mut text = valid_text(shown_bytes, cut_by_bytes)?;
    if cut_by_bytes {
        text = without_partial_line(text);
    }

    let mut lines = text.lines();
    let shown: Vec<&str> = lines.by_ref().take(limit).collect();
    let cut_by_limit = lines.next().is_some();

    let mut output: Vec<String> = shown
        .iter()
        .enumerate()
        .map(|(index, line)| format!("{}\t{line}", offset + index + 1))
        .collect();
    let next_offset = offset + shown.len();
    if cut_by_limit {
        output.push(format!(
            "[Cut at the limit of {limit} lines. Continue with offset {next_offset}.]"
        ));
    } else if cut_by_bytes {
        output.push(format!(
            "[Cut at the limit of {BYTE_LIMIT} bytes. Continue with offset {next_offset}.]"
        ));
    }

    Ok(output.join("\n"))
}

/// The byte limit may split a character at the end, which is not an error.
fn valid_text(bytes: &[u8], cut_by_bytes: bool) -> Result<&str, Utf8Error> {
    match str::from_utf8(bytes) {
        Ok(text) => Ok(text),
        Err(error) if cut_by_bytes && error.error_len().is_none() => {
            #[expect(
                clippy::indexing_slicing,
                reason = "`valid_up_to` is at most the length of `bytes`"
            )]
            let valid = &bytes[..error.valid_up_to()];
            str::from_utf8(valid)
        }
        Err(error) => Err(error),
    }
}

/// The last line may continue beyond the byte limit. If there is only one line, it is kept,
/// otherwise the read would show nothing.
fn without_partial_line(text: &str) -> &str {
    match text.trim_end_matches(|c| c != '\n') {
        "" => text,
        complete_lines => complete_lines,
    }
}
