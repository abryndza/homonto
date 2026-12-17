use crate::ui::scroll_list::rows::Rows;

/// The row at the top of a view the user scrolled up. It is a row in an item and not a row of the
/// whole list, so the view stays there when the width changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Anchor {
    index: usize,
    row: usize,
}

impl Anchor {
    /// The anchor at `top`, a row of the whole list. `None` when `top` is past the last row.
    pub(super) fn for_row(top: usize, rows: &Rows) -> Option<Self> {
        let mut row = top;
        for (index, &item_rows) in rows.per_item().iter().enumerate() {
            if row < item_rows {
                return Some(Self { index, row });
            }
            row -= item_rows;
        }
        None
    }

    /// The row of the whole list the anchor is at. An item that got shorter at a new width gives
    /// its last row, and one that is gone gives the end of the list.
    pub(super) fn top(self, rows: &Rows) -> usize {
        let above: usize = rows.per_item().iter().take(self.index).sum();
        let item_rows = rows.per_item().get(self.index).copied().unwrap_or_default();
        above + self.row.min(item_rows.saturating_sub(1))
    }
}
