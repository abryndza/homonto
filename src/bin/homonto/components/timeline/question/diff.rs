use std::ops::Range;

use ratatui::{
    style::{Color, Style, Stylize},
    text::{Line, Span},
};

const REMOVED: Style = Style::new()
    .fg(Color::White)
    .bg(Color::Rgb(122, 42, 51))
    .bold();
const ADDED: Style = Style::new()
    .fg(Color::White)
    .bg(Color::Rgb(55, 102, 42))
    .bold();

/// Adds all the old lines, then all the new ones. When they differ in one line, the words changed
/// in it are highlighted.
pub(super) fn push<'a>(lines: &mut Vec<Line<'a>>, before: &'a str, after: &'a str) {
    let before: Vec<Vec<&str>> = before.lines().map(words).collect();
    let after: Vec<Vec<&str>> = after.lines().map(words).collect();

    let (removed, added) = changed(&before, &after);
    let (removed_words, added_words) = match (before.get(removed.clone()), after.get(added.clone()))
    {
        (Some([old]), Some([new])) => changed(old, new),
        _ => (0..0, 0..0),
    };

    let sides = [
        (before, "- ".red(), REMOVED, removed.start, removed_words),
        (after, "+ ".green(), ADDED, added.start, added_words),
    ];
    for (side, sign, highlight, changed_line, changed_words) in sides {
        lines.extend(side.iter().enumerate().map(|(index, words)| {
            let changed_words = if index == changed_line {
                changed_words.clone()
            } else {
                0..0
            };
            let mut line = Line::from(sign.clone());
            line.extend(highlighted(words, &changed_words, highlight));
            line
        }));
    }
}

/// Each word with the whitespace character after it.
fn words(line: &str) -> Vec<&str> {
    line.split_inclusive(char::is_whitespace).collect()
}

/// What is left of each side without their common start and their common end.
fn changed<T: PartialEq>(before: &[T], after: &[T]) -> (Range<usize>, Range<usize>) {
    let same = |(old, new): &(&T, &T)| old == new;
    let start = before.iter().zip(after).take_while(same).count();
    let end = before
        .iter()
        .skip(start)
        .rev()
        .zip(after.iter().skip(start).rev())
        .take_while(same)
        .count();
    (start..before.len() - end, start..after.len() - end)
}

/// The words with those in `changed` in the style `highlight`, without the space after the last.
fn highlighted<'a>(
    words: &[&'a str],
    changed: &Range<usize>,
    highlight: Style,
) -> impl Iterator<Item = Span<'a>> {
    words.iter().enumerate().flat_map(move |(index, word)| {
        let (word, space) = word.split_at(word.trim_end().len());
        let style = |is_changed| if is_changed { highlight } else { Style::new() };
        let space_is_changed = changed.contains(&index) && index + 1 < changed.end;
        [
            Span::styled(word, style(changed.contains(&index))),
            Span::styled(space, style(space_is_changed)),
        ]
    })
}

#[cfg(test)]
mod tests {
    use ratatui::{buffer::Cell, layout::Rect, widgets::Paragraph};

    use super::*;
    use crate::test_support::render_to_buffer;

    #[test]
    fn only_the_changed_words_are_highlighted() {
        let cases = [
            ("is alowed now", "is allowed now", "alowed", "allowed"),
            ("alowed now", "allowed now", "alowed", "allowed"),
            ("is alowed", "is allowed", "alowed", "allowed"),
            ("is now", "is allowed now", "", "allowed"),
            ("is so now", "is now", "so", ""),
            ("a a", "a a a", "", "a"),
            ("żółty kot", "żółta kot", "żółty", "żółta"),
            ("one\r\ntwo\r\n", "one\r\nsix\r\n", "two", "six"),
            ("one\ntwo x\nthree", "one\ntwo y\nthree", "x", "y"),
            ("one\ntwo\nsame", "six\nten\nsame", "", ""),
            ("one\ntwo\nsame", "six\nsame", "", ""),
            ("same", "same", "", ""),
            ("is not so now", "is it now", "not so", "it"),
        ];

        for (before, after, removed, added) in cases {
            let mut lines = Vec::new();
            push(&mut lines, before, after);
            let buffer = render_to_buffer(Paragraph::new(lines), Rect::new(0, 0, 40, 14));
            let highlighted = |style: Style| -> String {
                let cells = buffer.content().iter();
                cells
                    .filter(|cell| Some(cell.bg) == style.bg)
                    .map(Cell::symbol)
                    .collect()
            };

            assert_eq!(highlighted(REMOVED), removed, "{before:?} -> {after:?}");
            assert_eq!(highlighted(ADDED), added, "{before:?} -> {after:?}");
        }
    }
}
