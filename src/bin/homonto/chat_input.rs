use ratatui::{buffer::Buffer, layout::Rect, style::Stylize, widgets::Widget};

#[derive(Default)]
pub(crate) struct ChatInput;

impl Widget for &ChatInput {
    fn render(self, area: Rect, buf: &mut Buffer) {
        "Type a message".dark_gray().render(area, buf);
    }
}
