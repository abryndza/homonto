//! Items for the tests of the list: texts that wrap between words.

use ratatui::{buffer::Buffer, widgets::Paragraph};

use crate::{
    framework::{Clock, Part},
    ui::{render_in, scroll_list::interface::Items, wrapped},
};

pub(super) struct Texts<'a>(pub(super) &'a [&'a str]);

impl Texts<'_> {
    fn paragraph(&self, index: usize) -> Paragraph<'_> {
        let text = self.0.get(index).copied().unwrap_or_default();
        wrapped(text.lines().map(Into::into).collect())
    }
}

impl Items for Texts<'_> {
    fn count(&self) -> usize {
        self.0.len()
    }

    fn rows(&self, index: usize, width: u16) -> usize {
        self.paragraph(index).line_count(width)
    }

    fn draw(&self, index: usize, part: Part, buf: &mut Buffer, _: &mut Clock) {
        render_in(self.paragraph(index), part, buf);
    }
}
