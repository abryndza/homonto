use ratatui::{
    buffer::Buffer,
    layout::{Position, Rect},
    widgets::{Paragraph, Widget},
};

use crate::framework::{
    hits::Hits,
    nodes::{ColumnNode, CustomNode, MapNode, Node, OnClickIn, ParagraphNode, WidgetNode},
};

/// What to draw in one frame, and which message a click on a part of it gives. `M` is the type
/// of those messages, usually the component's own enum.
pub(crate) struct Element<'a, M> {
    node: Box<dyn Node<M> + 'a>,
    /// Takes the rows left over in a `column`.
    fill: bool,
}

/// Where a node was drawn: the part of it on screen, and how many of its top rows are scrolled
/// out of view above it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Drawn {
    pub(crate) area: Rect,
    pub(crate) hidden_above: u16,
}

/// Where nodes write down, while they are drawn, which message a click on a part of the screen
/// gives.
pub(crate) trait HitSink<M> {
    fn add(&mut self, area: Rect, message: M);
}

/// Draws a tree and keeps from it, until the next frame, which message a click where gives.
pub(crate) struct Ui<M> {
    hits: Hits<M>,
}

/// Text that wraps as the paragraph says. Its rows come from `Paragraph::line_count`.
pub(crate) fn paragraph<'a, M: 'a>(paragraph: Paragraph<'a>) -> Element<'a, M> {
    Element::new(ParagraphNode(paragraph))
}

/// A ratatui widget `height` rows high, such as a text area.
pub(crate) fn widget<'a, M: 'a>(widget: impl Widget + 'a, height: u16) -> Element<'a, M> {
    Element::new(WidgetNode { widget, height })
}

/// Code that draws itself and writes its clickable parts down itself, in the area it gets. For
/// code that doesn't describe itself as elements yet.
pub(crate) fn custom<'a, M: 'a>(
    draw: impl FnOnce(Rect, &mut Buffer, &mut dyn HitSink<M>) + 'a,
) -> Element<'a, M> {
    Element::new(CustomNode(draw))
}

/// The children one below the other.
pub(crate) fn column<'a, M: 'a>(
    children: impl IntoIterator<Item = Element<'a, M>>,
) -> Element<'a, M> {
    Element::new(ColumnNode(children.into_iter().collect()))
}

impl<'a, M: 'a> Element<'a, M> {
    fn new(node: impl Node<M> + 'a) -> Self {
        Self {
            node: Box::new(node),
            fill: false,
        }
    }

    /// A click on `part`, in the element's own rows and columns, gives `message`.
    pub(crate) fn on_click_in(self, part: Rect, message: M) -> Self {
        Self {
            node: Box::new(OnClickIn {
                child: self.node,
                part,
                message,
            }),
            fill: self.fill,
        }
    }

    /// Takes the rows left over in a `column`.
    pub(crate) fn fill(self) -> Self {
        Self { fill: true, ..self }
    }

    /// Turns the messages of this element into the messages of the element around it.
    pub(crate) fn map<N: 'a>(self, f: impl Fn(M) -> N + 'a) -> Element<'a, N> {
        Element {
            node: Box::new(MapNode {
                child: self.node,
                f,
            }),
            fill: self.fill,
        }
    }

    /// Rows at `width`.
    pub(crate) fn rows(&self, width: u16) -> usize {
        self.node.rows(width)
    }

    pub(crate) fn fills(&self) -> bool {
        self.fill
    }

    /// Draws in `drawn` and writes the clickable parts down in `hits`. `Ui::draw` starts here;
    /// `custom` code calls it for the elements it draws itself.
    pub(crate) fn draw(self, drawn: Drawn, buf: &mut Buffer, hits: &mut dyn HitSink<M>) {
        self.node.draw(drawn, buf, hits);
    }
}

impl Drawn {
    /// A node drawn whole in `area`.
    pub(crate) fn whole(area: Rect) -> Self {
        Self {
            area,
            hidden_above: 0,
        }
    }
}

impl<M> Default for Ui<M> {
    fn default() -> Self {
        Self {
            hits: Hits::default(),
        }
    }
}

impl<M: Clone> Ui<M> {
    /// Draws `root` in `area`. The clickable parts of the frame before are forgotten.
    pub(crate) fn draw(&mut self, root: Element<'_, M>, area: Rect, buf: &mut Buffer) {
        self.hits.clear();
        root.draw(Drawn::whole(area), buf, &mut self.hits);
    }

    /// The message of the innermost part drawn at `position` in the last frame.
    pub(crate) fn click(&self, position: Position) -> Option<M> {
        self.hits.at(position).cloned()
    }
}

#[cfg(test)]
mod tests {
    use ratatui::{
        text::Line,
        widgets::{Paragraph, Wrap},
    };

    use super::*;

    #[derive(Clone, Debug, PartialEq)]
    enum Msg {
        Horse,
        Inner,
        Outer,
    }

    #[derive(Clone, Debug, PartialEq)]
    enum Parent {
        Child(Msg),
    }

    #[derive(Clone, Debug, PartialEq)]
    enum Root {
        Parent(Parent),
    }

    /// Where the horse is in the lines of `text`.
    const HORSE: Rect = Rect::new(3, 1, 10, 4);
    const AREA: Rect = Rect::new(0, 0, 20, 6);

    #[test]
    fn a_paragraph_is_as_high_as_its_wrapped_rows() {
        let element: Element<'_, Msg> =
            paragraph(Paragraph::new("one two three").wrap(Wrap { trim: false }));

        assert_eq!(element.rows(5), 3);
        assert_eq!(element.rows(20), 1);
    }

    #[test]
    fn a_widget_is_as_high_as_it_says() {
        let element: Element<'_, Msg> = widget(Line::from("text"), 2);

        assert_eq!(element.rows(80), 2);
    }

    #[test]
    fn a_column_is_as_high_as_its_children_with_their_clicks_and_maps() {
        let two_rows = || paragraph(Paragraph::new("a\nb"));
        let element = column([
            two_rows().map(Parent::Child),
            two_rows().on_click_in(HORSE, Msg::Horse).map(Parent::Child),
        ]);

        assert_eq!(element.rows(20), 4);
    }

    #[test]
    fn custom_code_without_fill_gets_no_rows_in_a_column() {
        let mut drawn_in = None;
        let mut ui = Ui::<Msg>::default();

        let root = column([
            custom(|area, _, _| drawn_in = Some(area)),
            widget(Line::from("text"), 2),
        ]);
        ui.draw(root, AREA, &mut Buffer::empty(AREA));

        assert_eq!(drawn_in.map(|area| area.height), Some(0));
    }

    #[test]
    fn a_column_gives_its_children_their_rows_and_the_rest_to_the_one_that_fills() {
        let mut filled = None;
        let mut ui = Ui::<Msg>::default();
        let mut buf = Buffer::empty(AREA);

        let root = column([
            custom(|area, _, _| filled = Some(area)).fill(),
            widget(Line::from("bottom"), 2),
        ]);
        ui.draw(root, AREA, &mut buf);

        assert_eq!(filled, Some(Rect::new(0, 0, 20, 4)));
        assert_eq!(row(&buf, 4), "bottom");
    }

    #[test]
    fn a_click_on_a_part_gives_its_message() {
        let mut ui = Ui::default();

        draw(&mut ui, text().on_click_in(HORSE, Msg::Horse));

        assert_eq!(ui.click(Position::new(6, 3)), Some(Msg::Horse));
        assert_eq!(ui.click(Position::new(2, 3)), None);
        assert_eq!(ui.click(Position::new(6, 5)), None);
    }

    #[test]
    fn where_parts_overlap_the_inner_one_wins() {
        let mut ui = Ui::default();

        let element = text()
            .on_click_in(HORSE, Msg::Inner)
            .on_click_in(AREA, Msg::Outer);
        draw(&mut ui, element);

        assert_eq!(ui.click(Position::new(6, 3)), Some(Msg::Inner));
        assert_eq!(ui.click(Position::new(0, 0)), Some(Msg::Outer));
    }

    #[test]
    fn a_click_gives_the_message_turned_by_every_map_around_the_part() {
        let mut ui = Ui::default();

        let element = text()
            .on_click_in(HORSE, Msg::Horse)
            .map(Parent::Child)
            .map(Root::Parent);
        draw(&mut ui, element);

        assert_eq!(
            ui.click(Position::new(6, 3)),
            Some(Root::Parent(Parent::Child(Msg::Horse)))
        );
    }

    #[test]
    fn a_new_frame_forgets_the_parts_of_the_last_one() {
        let mut ui = Ui::default();
        draw(&mut ui, text().on_click_in(HORSE, Msg::Horse));

        draw(&mut ui, text());

        assert_eq!(ui.click(Position::new(6, 3)), None);
    }

    #[test]
    fn a_part_scrolled_partly_out_of_view_is_clicked_where_it_shows() {
        let mut ui = Ui::default();

        // Two rows of the text are above the screen, so is the first row of the horse.
        draw_scrolled(&mut ui, text().on_click_in(HORSE, Msg::Horse), 2);

        assert_eq!(ui.click(Position::new(6, 0)), Some(Msg::Horse));
        assert_eq!(ui.click(Position::new(6, 2)), Some(Msg::Horse));
        assert_eq!(ui.click(Position::new(6, 3)), None);
    }

    #[test]
    fn a_part_scrolled_out_of_view_is_not_clicked() {
        let mut ui = Ui::default();

        draw_scrolled(&mut ui, text().on_click_in(HORSE, Msg::Horse), 5);

        assert_eq!(ui.click(Position::new(6, 0)), None);
    }

    #[test]
    fn a_part_below_the_area_is_not_clicked() {
        let mut ui = Ui::default();
        let mut buf = Buffer::empty(AREA);

        let short = Rect::new(0, 0, 20, 2);
        let root = custom(|_, buf, hits| {
            text()
                .on_click_in(HORSE, Msg::Horse)
                .draw(Drawn::whole(short), buf, hits);
        });
        ui.draw(root, AREA, &mut buf);

        assert_eq!(ui.click(Position::new(6, 1)), Some(Msg::Horse));
        assert_eq!(ui.click(Position::new(6, 2)), None);
    }

    #[test]
    fn a_paragraph_scrolled_partly_out_of_view_shows_its_lower_rows() {
        let mut ui = Ui::<Msg>::default();
        let mut buf = Buffer::empty(AREA);

        let root = custom(|area, buf, hits| {
            let drawn = Drawn {
                area: Rect { height: 2, ..area },
                hidden_above: 1,
            };
            paragraph(Paragraph::new("a\nb\nc")).draw(drawn, buf, hits);
        });
        ui.draw(root, AREA, &mut buf);

        assert_eq!([row(&buf, 0), row(&buf, 1)], ["b", "c"]);
    }

    /// Six lines, so that the horse fits in them.
    fn text<'a, M: 'a>() -> Element<'a, M> {
        paragraph(Paragraph::new("0\n1\n2\n3\n4\n5"))
    }

    fn draw<M: Clone>(ui: &mut Ui<M>, element: Element<'_, M>) {
        ui.draw(element, AREA, &mut Buffer::empty(AREA));
    }

    /// Draws `element` as part of a list scrolled so that `hidden_above` of its rows are above
    /// the screen.
    fn draw_scrolled<M: Clone>(ui: &mut Ui<M>, element: Element<'_, M>, hidden_above: u16) {
        let root = custom(move |area, buf, hits| {
            element.draw(Drawn { area, hidden_above }, buf, hits);
        });
        ui.draw(root, AREA, &mut Buffer::empty(AREA));
    }

    fn row(buf: &Buffer, y: u16) -> String {
        (0..buf.area.width)
            .filter_map(|x| buf.cell((x, y)).map(|cell| cell.symbol().to_owned()))
            .collect::<String>()
            .trim_end()
            .to_owned()
    }
}
