use std::borrow::Cow;

use ratatui::{style::Style, text::Span};

/// The first line of `text`, cut to `width` columns. A `…` at the end says that there is more.
pub(super) fn one_row(text: &str, width: usize) -> Cow<'_, str> {
    let line = text.lines().next().unwrap_or_default();
    if line.len() == text.len() && Span::raw(line).width() <= width {
        return line.into();
    }

    let mut columns = 1; // the `…`
    let mut row: String = Span::raw(line)
        .styled_graphemes(Style::default())
        .map(|grapheme| grapheme.symbol)
        .take_while(|symbol| {
            columns += Span::raw(*symbol).width();
            columns <= width
        })
        .collect();
    row.push('…');
    row.into()
}
