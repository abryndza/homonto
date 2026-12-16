use ratatui::{buffer::Buffer, layout::Rect};

use crate::{
    framework::{Clock, Part},
    ui::scroll_list::{
        anchor::Anchor,
        bottom_up::{BottomUp, fit},
        rows::Rows,
    },
};

/// What a `ScrollList` shows: items one below the other, counted from the top.
pub(crate) trait Items {
    fn count(&self) -> usize;

    /// Rows of item `index` in an area `width` columns wide. The list keeps the count until the
    /// item changes or the width does.
    fn rows(&self, index: usize, width: u16) -> usize;

    /// Draws the rows of item `index` that `part` shows.
    fn draw(&self, index: usize, part: Part, buf: &mut Buffer, clock: &mut Clock);
}

/// A list that keeps its newest row at the bottom until the user scrolls up. Only the items on
/// screen are drawn, and an item's rows are counted again only when it changes or the width does.
#[derive(Default)]
pub(crate) struct ScrollList {
    rows: Rows,
    /// `None` keeps the newest row in view.
    anchor: Option<Anchor>,
    /// Where the list was last drawn.
    area: Rect,
    /// The items drawn in the last frame, by index.
    drawn: Vec<(usize, Drawn)>,
}

/// Where an item was drawn, and how many rows it has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Drawn {
    pub(crate) part: Part,
    pub(crate) rows: usize,
}

impl ScrollList {
    /// Item `index` and every item after it changed, so their rows are counted again.
    pub(crate) fn changed(&mut self, index: usize) {
        self.rows.forget_from(index);
    }

    /// Brings the newest row back into view and keeps it there while the items grow.
    pub(crate) fn follow_newest(&mut self) {
        self.anchor = None;
    }

    /// As many rows as the list showed when it was last drawn.
    pub(crate) fn page(&self) -> usize {
        usize::from(self.area.height)
    }

    /// Draws from the bottom up, newest item first, until the area is full. The rows below the
    /// screen are skipped, and a list shorter than the area starts at its top.
    pub(crate) fn draw(
        &mut self,
        items: &impl Items,
        area: Rect,
        buf: &mut Buffer,
        clock: &mut Clock,
    ) {
        self.area = area;
        self.rows.measure(items, area.width);
        let top = self.top();
        let last_top = self.last_top();
        // A taller screen can reach the newest row without any scrolling.
        if top == last_top {
            self.anchor = None;
        }

        self.drawn.clear();
        let mut free = BottomUp {
            area: Rect {
                height: fit(self.rows.total(), area.height),
                ..area
            },
            rows_below: last_top - top,
        };
        for (index, &rows) in self.rows.per_item().iter().enumerate().rev() {
            if free.is_full() {
                break;
            }
            if let Some(part) = free.take(rows) {
                items.draw(index, part, buf, clock);
                self.drawn.push((index, Drawn { part, rows }));
            }
        }
    }

    /// Where item `index` was in the last draw. `None` when it was not on screen.
    pub(crate) fn drawn(&self, index: usize) -> Option<Drawn> {
        self.drawn
            .iter()
            .find(|(drawn_index, _)| *drawn_index == index)
            .map(|&(_, drawn)| drawn)
    }

    pub(crate) fn scroll_up(&mut self, items: &impl Items, rows: usize) {
        self.scroll_to(items, |top| top.saturating_sub(rows));
    }

    /// Back at the newest row, the view follows it again.
    pub(crate) fn scroll_down(&mut self, items: &impl Items, rows: usize) {
        self.scroll_to(items, |top| top + rows);
    }

    /// Counts what changed since the last draw first, so the view moves from what is there now.
    fn scroll_to(&mut self, items: &impl Items, new_top: impl FnOnce(usize) -> usize) {
        self.rows.measure(items, self.area.width);
        let top = new_top(self.top());
        self.anchor = if top < self.last_top() {
            Anchor::at(top, &self.rows)
        } else {
            None
        };
    }

    /// The first row on screen.
    fn top(&self) -> usize {
        let last_top = self.last_top();
        self.anchor
            .map_or(last_top, |anchor| anchor.top(&self.rows).min(last_top))
    }

    /// The first row on screen when the newest one is at the bottom.
    fn last_top(&self) -> usize {
        self.rows
            .total()
            .saturating_sub(usize::from(self.area.height))
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;
    use crate::{
        test_support::{buffer_text, draw_to_buffer, rows},
        ui::scroll_list::test_items::Texts,
    };

    const LETTERS: [&str; 4] = ["a", "b", "c", "d"];

    #[test]
    fn the_newest_rows_are_at_the_bottom() {
        let mut list = ScrollList::default();

        assert_eq!(screen(&mut list, &Texts(&LETTERS)), ["b", "c", "d"]);
    }

    #[test]
    fn a_list_shorter_than_the_area_starts_at_its_top() {
        let mut list = ScrollList::default();

        assert_eq!(screen(&mut list, &Texts(&["a"])), ["a", "", ""]);
    }

    #[test]
    fn scrolling_up_shows_the_rows_above_and_stops_at_the_first() {
        let mut list = ScrollList::default();
        let items = Texts(&["a", "b", "c", "d", "e"]);
        screen(&mut list, &items);

        list.scroll_up(&items, 1);
        assert_eq!(screen(&mut list, &items), ["b", "c", "d"]);

        list.scroll_up(&items, 100);
        assert_eq!(screen(&mut list, &items), ["a", "b", "c"]);
    }

    #[test]
    fn scrolling_down_to_the_newest_row_follows_it_again() {
        let mut list = ScrollList::default();
        screen(&mut list, &Texts(&LETTERS));
        list.scroll_up(&Texts(&LETTERS), 1);

        list.scroll_down(&Texts(&LETTERS), 100);

        let grown = Texts(&["a", "b", "c", "d", "e"]);
        assert_eq!(screen(&mut list, &grown), ["c", "d", "e"]);
    }

    #[test]
    fn following_the_newest_row_brings_it_back() {
        let mut list = ScrollList::default();
        screen(&mut list, &Texts(&LETTERS));
        list.scroll_up(&Texts(&LETTERS), 1);

        list.follow_newest();

        assert_eq!(screen(&mut list, &Texts(&LETTERS)), ["b", "c", "d"]);
    }

    #[test]
    fn an_item_that_grows_does_not_move_a_view_scrolled_up() {
        let mut list = ScrollList::default();
        screen(&mut list, &Texts(&LETTERS));
        list.scroll_up(&Texts(&LETTERS), 1);

        list.changed(3);

        let grown = Texts(&["a", "b", "c", "d\ne"]);
        assert_eq!(screen(&mut list, &grown), ["a", "b", "c"]);
    }

    #[test]
    fn a_changed_item_is_counted_again() {
        let mut list = ScrollList::default();
        screen(&mut list, &Texts(&["a", "b"]));

        list.changed(1);

        assert_eq!(screen(&mut list, &Texts(&["a", "b\nc"])), ["a", "b", "c"]);
    }

    #[test]
    fn the_item_at_the_top_stays_there_at_a_new_width() {
        let mut list = ScrollList::default();
        let items = Texts(&["one two", "three four", "five six"]);
        draw(&mut list, &items, Rect::new(0, 0, 20, 2));
        list.scroll_up(&items, 1);

        let screen = draw(&mut list, &items, Rect::new(0, 0, 5, 2));

        assert_eq!(rows(&screen, 5), ["one", "two"]);
    }

    #[test]
    fn it_tells_where_each_item_on_screen_was() {
        let mut list = ScrollList::default();

        screen(&mut list, &Texts(&["a", "b\nc\nd", "e"]));

        let part = |y, height, hidden_rows| Part {
            area: Rect::new(0, y, 20, height),
            hidden_rows,
        };
        assert_eq!(list.drawn(0), None);
        assert_eq!(
            list.drawn(1),
            Some(Drawn {
                part: part(0, 2, 1),
                rows: 3
            })
        );
        assert_eq!(
            list.drawn(2),
            Some(Drawn {
                part: part(2, 1, 0),
                rows: 1
            })
        );
    }

    #[test]
    fn a_page_is_as_high_as_the_list_was_drawn() {
        let mut list = ScrollList::default();

        screen(&mut list, &Texts(&LETTERS));

        assert_eq!(list.page(), 3);
    }

    /// Draws in an area 20 columns wide and 3 rows high.
    fn screen(list: &mut ScrollList, items: &Texts) -> Vec<String> {
        rows(&draw(list, items, Rect::new(0, 0, 20, 3)), 20)
    }

    fn draw(list: &mut ScrollList, items: &Texts, area: Rect) -> String {
        let now = Instant::now();
        let mut clock = Clock::new(now, now);
        let buffer = draw_to_buffer(area, |area, buf| list.draw(items, area, buf, &mut clock));
        buffer_text(&buffer)
    }
}
