use crate::ui::scroll_list::interface::Items;

/// How many rows each item takes, at one width. Holds the first `per_item.len()` items; `measure`
/// adds the rest.
#[derive(Default)]
pub(super) struct Rows {
    width: u16,
    /// `per_item[i]` is how many rows item `i` takes.
    per_item: Vec<usize>,
    /// The sum of `per_item`.
    total: usize,
}

impl Rows {
    /// Counts the items not counted yet and forgets those that are gone. At a new width, counts
    /// all of them again.
    pub(super) fn measure(&mut self, items: &impl Items, width: u16) {
        if width != self.width {
            self.width = width;
            self.forget_from(0);
        }
        self.forget_from(items.count());
        for index in self.per_item.len()..items.count() {
            let rows = items.rows(index, width);
            self.per_item.push(rows);
            self.total += rows;
        }
    }

    /// Forgets item `index` and every item after it, because it changed.
    pub(super) fn forget_from(&mut self, index: usize) {
        let index = index.min(self.per_item.len());
        let forgotten: usize = self.per_item.drain(index..).sum();
        self.total -= forgotten;
    }

    pub(super) fn per_item(&self) -> &[usize] {
        &self.per_item
    }

    pub(super) fn total(&self) -> usize {
        self.total
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::scroll_list::test_items::Texts;

    #[test]
    fn counts_the_rows_of_each_item() {
        let mut rows = Rows::default();

        // "one two" / "three four", then "hi".
        rows.measure(&Texts(&["one two three four", "hi"]), 10);

        assert_eq!(rows.per_item(), [2, 1]);
        assert_eq!(rows.total(), 3);
    }

    #[test]
    fn keeps_the_count_of_an_item_it_has_counted() {
        let mut rows = Rows::default();
        rows.measure(&Texts(&["hi"]), 10);

        rows.measure(&Texts(&["one two three four"]), 10);

        assert_eq!(rows.per_item(), [1]);
    }

    #[test]
    fn counts_a_forgotten_item_again() {
        let mut rows = Rows::default();
        rows.measure(&Texts(&["hi", "hi"]), 10);

        rows.forget_from(1);
        rows.measure(&Texts(&["hi", "one two three four"]), 10);

        assert_eq!(rows.per_item(), [1, 2]);
        assert_eq!(rows.total(), 3);
    }

    #[test]
    fn forgetting_an_item_not_counted_yet_keeps_the_others() {
        let mut rows = Rows::default();
        rows.measure(&Texts(&["hi"]), 10);

        // Items 1 and 2 came after the last frame; then item 2 changed.
        rows.forget_from(2);

        assert_eq!(rows.per_item(), [1]);
        assert_eq!(rows.total(), 1);
    }

    #[test]
    fn an_item_that_is_gone_is_forgotten() {
        let mut rows = Rows::default();
        rows.measure(&Texts(&["hi", "one two three four"]), 10);

        rows.measure(&Texts(&["hi"]), 10);

        assert_eq!(rows.per_item(), [1]);
        assert_eq!(rows.total(), 1);
    }

    #[test]
    fn a_new_width_counts_every_item_again() {
        let mut rows = Rows::default();
        rows.measure(&Texts(&["one two three four"]), 10);

        rows.measure(&Texts(&["one two three four"]), 30);

        assert_eq!(rows.per_item(), [1]);
        assert_eq!(rows.total(), 1);
    }
}
