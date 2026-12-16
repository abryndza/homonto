use std::borrow::Cow;

use ratatui::{
    buffer::Buffer,
    text::{Line, Span},
    widgets::{Paragraph, Widget, Wrap},
};
use unicode_truncate::UnicodeTruncateStr;

use crate::framework::Part;

/// Wraps between words and keeps the indent of each line.
pub(crate) fn wrapped(lines: Vec<Line<'_>>) -> Paragraph<'_> {
    Paragraph::new(lines).wrap(Wrap { trim: false })
}

/// Draws the rows of `paragraph` that `part` shows.
pub(crate) fn render_in(paragraph: Paragraph<'_>, part: Part, buf: &mut Buffer) {
    paragraph
        .scroll((part.hidden_rows, 0))
        .render(part.area, buf);
}

/// The first line of `text`, cut to `width` columns. A `…` at the end says that there is more.
pub(crate) fn one_row(text: &str, width: usize) -> Cow<'_, str> {
    let line = text.lines().next().unwrap_or_default();
    if line.len() == text.len() && Span::raw(line).width() <= width {
        return line.into();
    }

    let (cut, _) = line.unicode_truncate(width.saturating_sub(1));
    format!("{cut}…").into()
}

#[cfg(test)]
mod tests {
    use super::one_row;

    #[test]
    fn a_wide_character_that_does_not_fit_before_the_mark_is_left_out() {
        // "日本語" is 6 columns; the second character would end in the last column, where the `…` goes.
        assert_eq!(one_row("日本語", 5), "日本…");
        assert_eq!(one_row("日本語", 4), "日…");
        assert_eq!(one_row("日本語", 6), "日本語");
    }
}
