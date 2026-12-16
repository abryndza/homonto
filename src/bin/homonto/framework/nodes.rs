use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Layout, Rect},
    widgets::{Paragraph, Widget},
};

use crate::framework::{
    hits::Mapped,
    interface::{Drawn, Element, HitSink},
};

/// One node of the tree. Each constructor of `Element` makes one of the types below.
pub(super) trait Node<M> {
    /// Rows at `width`.
    fn rows(&self, width: u16) -> usize;

    /// Draws itself in `drawn` and writes its clickable parts down in `hits`.
    fn draw(self: Box<Self>, drawn: Drawn, buf: &mut Buffer, hits: &mut dyn HitSink<M>);
}

pub(super) struct ParagraphNode<'a>(pub(super) Paragraph<'a>);

impl<M> Node<M> for ParagraphNode<'_> {
    fn rows(&self, width: u16) -> usize {
        self.0.line_count(width)
    }

    fn draw(self: Box<Self>, drawn: Drawn, buf: &mut Buffer, _: &mut dyn HitSink<M>) {
        self.0
            .scroll((drawn.hidden_above, 0))
            .render(drawn.area, buf);
    }
}

pub(super) struct WidgetNode<W> {
    pub(super) widget: W,
    pub(super) height: u16,
}

impl<M, W: Widget> Node<M> for WidgetNode<W> {
    fn rows(&self, _: u16) -> usize {
        usize::from(self.height)
    }

    /// A widget can't scroll, so it is drawn from its top whatever `hidden_above` says.
    fn draw(self: Box<Self>, drawn: Drawn, buf: &mut Buffer, _: &mut dyn HitSink<M>) {
        self.widget.render(drawn.area, buf);
    }
}

pub(super) struct CustomNode<F>(pub(super) F);

impl<M, F> Node<M> for CustomNode<F>
where
    F: FnOnce(Rect, &mut Buffer, &mut dyn HitSink<M>),
{
    /// It takes the room it is given, so it goes with `fill`.
    fn rows(&self, _: u16) -> usize {
        0
    }

    fn draw(self: Box<Self>, drawn: Drawn, buf: &mut Buffer, hits: &mut dyn HitSink<M>) {
        (self.0)(drawn.area, buf, hits);
    }
}

pub(super) struct OnClickIn<'a, M> {
    pub(super) child: Box<dyn Node<M> + 'a>,
    pub(super) part: Rect,
    pub(super) message: M,
}

impl<M> Node<M> for OnClickIn<'_, M> {
    fn rows(&self, width: u16) -> usize {
        self.child.rows(width)
    }

    /// The part is written down before the child, so a part inside the child wins over it.
    fn draw(self: Box<Self>, drawn: Drawn, buf: &mut Buffer, hits: &mut dyn HitSink<M>) {
        if let Some(on_screen) = drawn.to_screen(self.part) {
            hits.add(on_screen, self.message);
        }
        self.child.draw(drawn, buf, hits);
    }
}

pub(super) struct MapNode<'a, N, F> {
    pub(super) child: Box<dyn Node<N> + 'a>,
    pub(super) f: F,
}

impl<M, N, F: Fn(N) -> M> Node<M> for MapNode<'_, N, F> {
    fn rows(&self, width: u16) -> usize {
        self.child.rows(width)
    }

    fn draw(self: Box<Self>, drawn: Drawn, buf: &mut Buffer, hits: &mut dyn HitSink<M>) {
        let mut mapped = Mapped {
            parent: hits,
            f: &self.f,
        };
        self.child.draw(drawn, buf, &mut mapped);
    }
}

pub(super) struct ColumnNode<'a, M>(pub(super) Vec<Element<'a, M>>);

impl<M> Node<M> for ColumnNode<'_, M> {
    fn rows(&self, width: u16) -> usize {
        self.0.iter().map(|child| child.rows(width)).sum()
    }

    /// Each child gets its rows, and the children that fill share what is left. The column is
    /// drawn whole: `hidden_above` is for paragraphs.
    fn draw(self: Box<Self>, drawn: Drawn, buf: &mut Buffer, hits: &mut dyn HitSink<M>) {
        let width = drawn.area.width;
        let heights = self.0.iter().map(|child| {
            if child.fills() {
                Constraint::Fill(1)
            } else {
                Constraint::Length(fit(child.rows(width)))
            }
        });
        let areas = Layout::vertical(heights).split(drawn.area);

        for (child, &area) in self.0.into_iter().zip(areas.iter()) {
            child.draw(Drawn::whole(area), buf, hits);
        }
    }
}

/// `rows` as a `u16`, which also takes care of a count too big for one.
fn fit(rows: usize) -> u16 {
    u16::try_from(rows).unwrap_or(u16::MAX)
}
