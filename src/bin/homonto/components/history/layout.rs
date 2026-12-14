use crate::components::history::{entry::Entry, wrap};

/// How many rows each entry takes, at one width. Holds the first `rows.len()` entries;
/// `measure` adds the rest.
#[derive(Default)]
pub(super) struct Layout {
    width: u16,
    /// `rows[i]` is how many rows entry `i` takes.
    rows: Vec<usize>,
    /// The sum of `rows`, kept up to date on every change.
    total_height: usize,
}

impl Layout {
    /// Counts the entries not counted yet. At a new width, counts all of them again.
    pub(super) fn measure(&mut self, entries: &[Entry], width: u16) {
        if width != self.width {
            self.width = width;
            self.forget_from(0);
        }
        for entry in entries.iter().skip(self.rows.len()) {
            let rows = wrap::calculate_rows(entry.text(), width);
            self.rows.push(rows);
            self.total_height += rows;
        }
    }

    /// Forgets entry `index` and every entry after it, because it changed.
    pub(super) fn forget_from(&mut self, index: usize) {
        let index = index.min(self.rows.len());
        let forgotten: usize = self.rows.drain(index..).sum();
        self.total_height -= forgotten;
    }

    pub(super) fn rows(&self) -> &[usize] {
        &self.rows
    }

    pub(super) fn total_height(&self) -> usize {
        self.total_height
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_the_rows_of_each_entry() {
        let mut layout = Layout::default();

        // "› one two" / "three four" and the blank line, then "› hi" and the blank line.
        layout.measure(&messages(["one two three four", "hi"]), 10);

        assert_eq!(layout.rows(), [3, 2]);
        assert_eq!(layout.total_height(), 5);
    }

    #[test]
    fn keeps_the_count_of_an_entry_it_has_counted() {
        let mut layout = Layout::default();
        layout.measure(&messages(["hi"]), 10);

        layout.measure(&messages(["one two three four"]), 10);

        assert_eq!(layout.rows(), [2]);
    }

    #[test]
    fn counts_a_forgotten_entry_again() {
        let mut layout = Layout::default();
        layout.measure(&messages(["hi", "hi"]), 10);

        layout.forget_from(1);
        layout.measure(&messages(["hi", "one two three four"]), 10);

        assert_eq!(layout.rows(), [2, 3]);
        assert_eq!(layout.total_height(), 5);
    }

    #[test]
    fn forgetting_an_entry_not_counted_yet_keeps_the_others() {
        let mut layout = Layout::default();
        layout.measure(&messages(["hi"]), 10);

        // Entries 1 and 2 came after the last frame; a chunk grows entry 2.
        layout.forget_from(2);

        assert_eq!(layout.rows(), [2]);
        assert_eq!(layout.total_height(), 2);
    }

    #[test]
    fn a_new_width_counts_every_entry_again() {
        let mut layout = Layout::default();
        layout.measure(&messages(["one two three four"]), 10);

        layout.measure(&messages(["one two three four"]), 30);

        assert_eq!(layout.rows(), [2]);
        assert_eq!(layout.total_height(), 2);
    }

    fn messages<const N: usize>(texts: [&str; N]) -> Vec<Entry> {
        texts
            .map(|text| Entry::UserMessage(text.to_owned()))
            .into_iter()
            .collect()
    }
}
