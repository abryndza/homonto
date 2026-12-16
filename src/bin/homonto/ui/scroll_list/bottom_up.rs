use ratatui::layout::Rect;

use crate::framework::Part;

/// The part of an area not drawn yet. It shrinks from the bottom up.
pub(super) struct BottomUp {
    pub(super) area: Rect,
    /// Rows below the screen that are still to be skipped.
    pub(super) rows_below: usize,
}

impl BottomUp {
    pub(super) fn is_full(&self) -> bool {
        self.area.height == 0
    }

    /// Where the last rows of an item `rows` rows high go: at the bottom of the free area. The
    /// rows that don't fit are the first ones. `None` when the item is below the screen.
    pub(super) fn take(&mut self, rows: usize) -> Option<Part> {
        if rows <= self.rows_below {
            self.rows_below -= rows;
            return None;
        }

        let rows = rows - self.rows_below;
        self.rows_below = 0;
        let shown = fit(rows, self.area.height);
        self.area.height -= shown;
        Some(Part {
            area: Rect {
                y: self.area.bottom(),
                height: shown,
                ..self.area
            },
            // `scroll` takes a `u16`; with more hidden rows than that, rows from the middle show.
            hidden_rows: u16::try_from(rows - usize::from(shown)).unwrap_or(u16::MAX),
        })
    }
}

/// `rows` limited to `max`, which also takes care of a count too big for a `u16`.
pub(super) fn fit(rows: usize, max: u16) -> u16 {
    u16::try_from(rows).map_or(max, |rows| rows.min(max))
}
