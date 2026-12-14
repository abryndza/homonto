use crate::components::history::layout::Layout;

/// The row at the top of a view the user scrolled up. It is a place in a part of the history
/// and not a row number, so the view stays there when the width changes.
#[derive(Clone, Copy)]
pub(super) enum Anchor {
    Header {
        row: usize,
    },
    Entry {
        index: usize,
        row: usize,
    },
    /// Only when the footer is taller than the screen.
    Footer {
        row: usize,
    },
}

impl Anchor {
    /// The anchor at `top`, a row of the whole history.
    pub(super) fn at(top: usize, header_rows: usize, layout: &Layout) -> Self {
        if top < header_rows {
            return Self::Header { row: top };
        }

        let mut row = top - header_rows;
        for (index, &rows) in layout.rows().iter().enumerate() {
            if row < rows {
                return Self::Entry { index, row };
            }
            row -= rows;
        }
        Self::Footer { row }
    }

    /// The row of the whole history the anchor is at. A part that got shorter at a new width
    /// gives its last row.
    pub(super) fn top(self, header_rows: usize, layout: &Layout) -> usize {
        match self {
            Self::Header { row } => row.min(header_rows.saturating_sub(1)),
            Self::Entry { index, row } => {
                let above: usize = layout.rows().iter().take(index).sum();
                let rows = layout.rows().get(index).copied().unwrap_or_default();
                header_rows + above + row.min(rows.saturating_sub(1))
            }
            Self::Footer { row } => header_rows + layout.total_height() + row,
        }
    }
}
