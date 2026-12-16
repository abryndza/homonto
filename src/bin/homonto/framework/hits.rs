use ratatui::layout::{Position, Rect};

use crate::framework::interface::{Drawn, HitSink};

/// The clickable parts of the last frame, in the order they were drawn.
pub(super) struct Hits<M>(Vec<(Rect, M)>);

impl<M> Default for Hits<M> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<M> Hits<M> {
    pub(super) fn clear(&mut self) {
        self.0.clear();
    }

    /// A part is added before the parts inside it, so the last one that holds `position` is the
    /// innermost.
    pub(super) fn at(&self, position: Position) -> Option<&M> {
        self.0
            .iter()
            .rev()
            .find(|(area, _)| area.contains(position))
            .map(|(_, message)| message)
    }
}

impl<M> HitSink<M> for Hits<M> {
    fn add(&mut self, area: Rect, message: M) {
        self.0.push((area, message));
    }
}

/// Writes down a child's click as a click of its parent: the message goes through `f`.
pub(super) struct Mapped<'s, M, F> {
    pub(super) parent: &'s mut dyn HitSink<M>,
    pub(super) f: &'s F,
}

impl<M, N, F: Fn(N) -> M> HitSink<N> for Mapped<'_, M, F> {
    fn add(&mut self, area: Rect, message: N) {
        self.parent.add(area, (self.f)(message));
    }
}

impl Drawn {
    /// Where `local`, a part in the node's own rows and columns, is on screen. Only what shows:
    /// `None` when none of it does.
    pub(super) fn to_screen(self, local: Rect) -> Option<Rect> {
        let rows_scrolled_away = self.hidden_above.saturating_sub(local.y);
        let on_screen = Rect {
            x: self.area.x.saturating_add(local.x),
            y: self
                .area
                .y
                .saturating_add(local.y.saturating_sub(self.hidden_above)),
            width: local.width,
            height: local.height.saturating_sub(rows_scrolled_away),
        };

        let visible = on_screen.intersection(self.area);
        (!visible.is_empty()).then_some(visible)
    }
}
