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
    let shown_bytes = &window[..window.len().min(BYTE_LIMIT)];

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
            str::from_utf8(&bytes[..error.valid_up_to()])
        }
        Err(error) => Err(error),
    }
}

/// The last line may continue beyond the byte limit. If there is only one line, it is kept,
/// otherwise the read would show nothing.
fn without_partial_line(text: &str) -> &str {
    match text.rfind('\n') {
        Some(end) => &text[..=end],
        None => text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn numbered(text: &str, offset: usize, limit: usize) -> String {
        number_lines(text.as_bytes(), offset, limit).expect("valid UTF-8")
    }

    #[test]
    fn lines_are_numbered_from_1_as_number_tab_text() {
        assert_eq!(numbered("a\n\nc\n", 0, 10), "1\ta\n2\t\n3\tc");
    }

    #[test]
    fn numbers_continue_after_the_skipped_lines() {
        assert_eq!(numbered("c\nd\n", 2, 10), "3\tc\n4\td");
    }

    #[test]
    fn an_empty_window_gives_an_empty_output() {
        assert_eq!(numbered("", 0, 10), "");
    }

    #[test]
    fn lines_over_the_limit_are_cut_with_the_offset_to_continue() {
        assert_eq!(
            numbered("a\nb\nc\n", 5, 2),
            "6\ta\n7\tb\n[Cut at the limit of 2 lines. Continue with offset 7.]"
        );
    }

    #[test]
    fn exactly_the_limit_of_lines_is_not_cut() {
        assert_eq!(numbered("a\nb\n", 0, 2), "1\ta\n2\tb");
    }

    #[test]
    fn a_window_over_the_byte_limit_ends_at_the_last_whole_line() {
        let line = "x".repeat(99);
        let text = format!("{line}\n").repeat(BYTE_LIMIT / 100 + 2);

        let output = numbered(&text, 0, usize::MAX);

        let shown = BYTE_LIMIT / 100;
        assert!(output.ends_with(&format!(
            "\n[Cut at the limit of {BYTE_LIMIT} bytes. Continue with offset {shown}.]"
        )));
        assert_eq!(output.lines().count(), shown + 1);
    }

    #[test]
    fn a_character_split_by_the_byte_limit_is_not_an_error() {
        let mut text = "a\n".to_owned();
        text.push('x');
        text.push_str(&"ł".repeat(BYTE_LIMIT));

        let output = numbered(&text, 0, usize::MAX);

        assert!(output.starts_with("1\ta\n[Cut at the limit"));
    }

    #[test]
    fn a_single_line_over_the_byte_limit_is_shown_cut() {
        let text = "x".repeat(BYTE_LIMIT + 1);

        let output = numbered(&text, 0, usize::MAX);

        assert!(output.starts_with(&format!("1\t{}\n[Cut", "x".repeat(BYTE_LIMIT))));
        assert!(output.ends_with("Continue with offset 1.]"));
    }

    #[test]
    fn bytes_that_are_not_utf8_are_an_error() {
        assert!(number_lines(&[b'a', 0xff, b'\n'], 0, 10).is_err());
    }
}
