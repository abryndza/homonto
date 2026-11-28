use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::Stylize,
    widgets::{Paragraph, Widget},
};

#[derive(Default)]
pub(crate) struct History;

impl Widget for &History {
    fn render(self, area: Rect, buf: &mut Buffer) {
        Paragraph::new("No messages yet".dark_gray()).render(area, buf);
    }
}
