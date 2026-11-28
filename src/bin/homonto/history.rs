use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::Stylize,
    widgets::{Block, Paragraph, Widget},
};

#[derive(Default)]
pub(crate) struct History;

impl Widget for &History {
    fn render(self, area: Rect, buf: &mut Buffer) {
        Paragraph::new("No messages yet".dark_gray())
            .block(Block::bordered().title("History"))
            .render(area, buf);
    }
}
