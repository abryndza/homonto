//! The only place that wraps history text, so counting rows and drawing them agree.

use ratatui::{
    buffer::Buffer,
    layout::Rect,
    text::Text,
    widgets::{Paragraph, Widget, Wrap},
};

const WRAP: Wrap = Wrap { trim: false };

/// Wraps the whole text: costs as much as the text is long.
pub(super) fn calculate_rows(text: Text<'_>, width: u16) -> usize {
    Paragraph::new(text).wrap(WRAP).line_count(width)
}

/// Draws `text` wrapped to `area`, without its first `hidden_rows` rows.
pub(super) fn draw(text: Text<'_>, hidden_rows: usize, area: Rect, buf: &mut Buffer) {
    // `scroll` takes a `u16`; an entry with more hidden rows than that shows rows from
    // its middle, as the whole history did before it was split into entries.
    let scroll = u16::try_from(hidden_rows).unwrap_or(u16::MAX);
    Paragraph::new(text)
        .wrap(WRAP)
        .scroll((scroll, 0))
        .render(area, buf);
}

#[cfg(test)]
mod tests {
    use ratatui::buffer::Cell;

    use super::*;
    use crate::test_support::rows;

    const SENTENCE: &str = "one two three four five six";

    #[test]
    fn a_line_breaks_between_words() {
        // 19 characters, but the words don't split: "› aaaaa" / "bbbbb" / "ccccc".
        let rows = calculate_rows(Text::from("› aaaaa bbbbb ccccc"), 10);

        assert_eq!(rows, 3);
    }

    #[test]
    fn draws_the_rows_below_the_hidden_ones() {
        let screen = render(SENTENCE, 1, 10, 2);

        assert_eq!(rows(&screen, 10), ["three four", "five six"]);
    }

    #[test]
    fn draws_as_many_rows_as_it_counts() {
        let counted = calculate_rows(Text::from(SENTENCE), 10);

        let screen = render(SENTENCE, 0, 10, 5);

        let drawn = rows(&screen, 10)
            .iter()
            .filter(|row| !row.is_empty())
            .count();
        assert_eq!(drawn, counted);
    }

    fn render(text: &str, hidden_rows: usize, width: u16, height: u16) -> String {
        let area = Rect::new(0, 0, width, height);
        let mut buf = Buffer::empty(area);
        draw(Text::from(text), hidden_rows, area, &mut buf);
        buf.content().iter().map(Cell::symbol).collect()
    }
}
