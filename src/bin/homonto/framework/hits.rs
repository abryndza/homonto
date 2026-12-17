use ratatui::layout::{Position, Rect};

/// The clickable parts of one component in the last frame. `T` is the component's own type of
/// target, so a click goes back to the component that drew the part.
pub(crate) struct Hits<T>(Vec<(Rect, T)>);

/// Where a paragraph was drawn: the rows of it on screen, and how many of its first rows are
/// scrolled out of view above them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Part {
    pub(crate) area: Rect,
    pub(crate) hidden_rows: u16,
}

impl<T> Default for Hits<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<T: Copy> Hits<T> {
    /// Forgets the parts of the frame before. The component calls it when it starts to draw.
    pub(crate) fn clear(&mut self) {
        self.0.clear();
    }

    pub(crate) fn add(&mut self, area: Rect, target: T) {
        self.0.push((area, target));
    }

    /// Where parts overlap, the one added last wins, so a part inside another is added after it.
    pub(crate) fn target_at(&self, position: Position) -> Option<T> {
        self.0
            .iter()
            .rev()
            .find(|(area, _)| area.contains(position))
            .map(|&(_, target)| target)
    }
}

impl Part {
    /// Where `local`, counted in the paragraph's own rows and columns, is on screen. Empty when
    /// none of it shows.
    pub(crate) fn to_screen(self, local: Rect) -> Rect {
        let rows_above_screen = self.hidden_rows.saturating_sub(local.y);
        let on_screen = Rect {
            x: self.area.x.saturating_add(local.x),
            y: self
                .area
                .y
                .saturating_add(local.y.saturating_sub(self.hidden_rows)),
            width: local.width,
            height: local.height.saturating_sub(rows_above_screen),
        };
        on_screen.intersection(self.area)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Target {
        Panel,
        Button,
    }

    const PANEL: Rect = Rect::new(10, 5, 20, 4);
    const BUTTON: Rect = Rect::new(12, 7, 6, 1);

    #[test]
    fn a_click_on_a_part_gives_its_target() {
        let hits = hits([(BUTTON, Target::Button)]);

        assert_eq!(hits.target_at(Position::new(12, 7)), Some(Target::Button));
        assert_eq!(hits.target_at(Position::new(17, 7)), Some(Target::Button));
    }

    #[test]
    fn a_click_beside_every_part_gives_nothing() {
        let hits = hits([(BUTTON, Target::Button)]);

        for beside in [(11, 7), (18, 7), (12, 6), (12, 8)] {
            assert_eq!(hits.target_at(beside.into()), None, "{beside:?}");
        }
    }

    #[test]
    fn where_parts_overlap_the_one_added_last_wins() {
        let hits = hits([(PANEL, Target::Panel), (BUTTON, Target::Button)]);

        assert_eq!(hits.target_at(Position::new(12, 7)), Some(Target::Button));
        assert_eq!(hits.target_at(Position::new(10, 5)), Some(Target::Panel));
    }

    #[test]
    fn clearing_forgets_the_parts_of_the_last_frame() {
        let mut hits = hits([(BUTTON, Target::Button)]);

        hits.clear();

        assert_eq!(hits.target_at(Position::new(12, 7)), None);
    }

    #[test]
    fn a_part_of_a_paragraph_drawn_whole_moves_with_the_paragraph() {
        let paragraph = Part {
            area: Rect::new(10, 5, 20, 4),
            hidden_rows: 0,
        };

        let button = paragraph.to_screen(Rect::new(2, 2, 6, 1));

        assert_eq!(button, Rect::new(12, 7, 6, 1));
    }

    #[test]
    fn the_rows_of_a_part_scrolled_above_the_screen_are_cut_off() {
        // The paragraph's first 2 rows are above the screen, so is the first row of the part.
        let paragraph = Part {
            area: Rect::new(0, 0, 20, 4),
            hidden_rows: 2,
        };

        let horse = paragraph.to_screen(Rect::new(3, 1, 10, 4));

        assert_eq!(horse, Rect::new(3, 0, 10, 3));
    }

    #[test]
    fn a_part_below_the_scrolled_rows_moves_up_by_them() {
        let paragraph = Part {
            area: Rect::new(0, 0, 20, 6),
            hidden_rows: 2,
        };

        let button = paragraph.to_screen(Rect::new(2, 4, 6, 1));

        assert_eq!(button, Rect::new(2, 2, 6, 1));
    }

    #[test]
    fn a_part_scrolled_out_of_view_is_empty() {
        let paragraph = Part {
            area: Rect::new(0, 0, 20, 4),
            hidden_rows: 5,
        };

        let horse = paragraph.to_screen(Rect::new(3, 1, 10, 4));

        assert!(horse.is_empty(), "{horse:?}");
    }

    #[test]
    fn the_cells_of_a_part_outside_the_drawn_rows_are_cut_off() {
        // Only the first 2 rows of the paragraph fit on screen, and they are 8 columns wide.
        let paragraph = Part {
            area: Rect::new(0, 0, 8, 2),
            hidden_rows: 0,
        };

        let horse = paragraph.to_screen(Rect::new(3, 1, 10, 4));

        assert_eq!(horse, Rect::new(3, 1, 5, 1));
    }

    fn hits<const N: usize>(parts: [(Rect, Target); N]) -> Hits<Target> {
        let mut hits = Hits::default();
        for (area, target) in parts {
            hits.add(area, target);
        }
        hits
    }
}
