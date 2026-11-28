use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::Stylize,
    widgets::{Block, Paragraph, Widget},
};

#[derive(Default)]
pub(crate) struct ChatInput;

impl Widget for &ChatInput {
    fn render(self, area: Rect, buf: &mut Buffer) {
        Paragraph::new("Type a message".dark_gray())
            .block(Block::bordered().title("Message"))
            .render(area, buf);
    }
}
