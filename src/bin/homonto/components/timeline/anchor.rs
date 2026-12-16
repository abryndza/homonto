use crate::components::timeline::layout::Layout;

/// How many rows the header takes, so it cannot be mixed up with a row of the timeline.
#[derive(Clone, Copy)]
pub(super) struct HeaderRows(pub(super) usize);

/// The row at the top of a view the user scrolled up. It is a place in a part of the timeline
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
    /// In the footer or in the question below it. Only when they are taller than the screen.
    Footer {
        row: usize,
    },
}

impl Anchor {
    /// The anchor at `top`, a row of the whole timeline.
    pub(super) fn at(top: usize, header: HeaderRows, layout: &Layout) -> Self {
        if top < header.0 {
            return Self::Header { row: top };
        }

        let mut row = top - header.0;
        for (index, &rows) in layout.rows().iter().enumerate() {
            if row < rows {
                return Self::Entry { index, row };
            }
            row -= rows;
        }
        Self::Footer { row }
    }

    /// The row of the whole timeline the anchor is at. A part that got shorter at a new width
    /// gives its last row.
    pub(super) fn top(self, header: HeaderRows, layout: &Layout) -> usize {
        match self {
            Self::Header { row } => row.min(header.0.saturating_sub(1)),
            Self::Entry { index, row } => {
                let above: usize = layout.rows().iter().take(index).sum();
                let rows = layout.rows().get(index).copied().unwrap_or_default();
                header.0 + above + row.min(rows.saturating_sub(1))
            }
            Self::Footer { row } => header.0 + layout.total_height() + row,
        }
    }
}
