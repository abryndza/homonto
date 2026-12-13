use std::io::{self, Cursor};

use crossterm::{clipboard::CopyToClipboard, execute};
use ratatui::{Terminal, TerminalOptions, Viewport, layout::Rect, widgets::Widget};
use ratatui_crossterm::CrosstermBackend;
use tokio::io::{AsyncWrite, AsyncWriteExt};

/// Draws into memory and writes the result to the terminal without blocking, so a slow
/// terminal holds up neither the keys nor the agent loop.
pub(crate) struct Screen<W> {
    terminal: Terminal<CrosstermBackend<Vec<u8>>>,
    output: W,
    /// What the terminal has not confirmed yet. The position is how much `output` has taken.
    unwritten: Cursor<Vec<u8>>,
    /// The area of the last frame.
    area: Rect,
}

impl<W: AsyncWrite + Unpin> Screen<W> {
    pub(crate) fn new(output: W, viewport: Viewport) -> io::Result<Self> {
        let backend = CrosstermBackend::new(Vec::new());
        Ok(Self {
            terminal: Terminal::with_options(backend, TerminalOptions { viewport })?,
            output,
            unwritten: Cursor::default(),
            area: Rect::default(),
        })
    }

    pub(crate) const fn area(&self) -> Rect {
        self.area
    }

    /// The frame reaches the terminal during `flush`. It holds only what changed since the
    /// last one, so no frame may be skipped; draw the next one once `is_flushed`.
    pub(crate) fn draw(&mut self, widget: impl Widget) -> io::Result<()> {
        self.area = self
            .terminal
            .draw(|frame| frame.render_widget(widget, frame.area()))?
            .area;
        self.take_drawn();
        Ok(())
    }

    /// OSC 52: the terminal puts the text on the system clipboard, also over SSH. Like a
    /// frame, it goes out during `flush`.
    pub(crate) fn copy_to_clipboard(&mut self, text: &str) -> io::Result<()> {
        execute!(
            self.terminal.backend_mut(),
            CopyToClipboard::to_clipboard_from(text)
        )?;
        self.take_drawn();
        Ok(())
    }

    fn take_drawn(&mut self) {
        let drawn = self.terminal.backend_mut().writer_mut();
        self.unwritten.get_mut().append(drawn);
    }

    pub(crate) const fn is_flushed(&self) -> bool {
        self.unwritten.get_ref().is_empty()
    }

    /// After the future is dropped, the next call goes on where this one stopped.
    pub(crate) async fn flush(&mut self) -> io::Result<()> {
        self.output.write_all_buf(&mut self.unwritten).await?;
        self.output.flush().await?;

        self.unwritten.get_mut().clear();
        self.unwritten.set_position(0);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use futures_util::FutureExt;
    use tokio::io::{AsyncReadExt, duplex};

    use super::*;

    const VIEWPORT: Viewport = Viewport::Fixed(Rect::new(0, 0, 20, 2));

    #[tokio::test]
    async fn a_frame_reaches_the_terminal_during_flush() {
        let mut screen = Screen::new(Vec::new(), VIEWPORT).unwrap();

        screen.draw("Hello").unwrap();
        assert_eq!(written(&screen.output), "");
        assert!(!screen.is_flushed());

        screen.flush().await.unwrap();
        assert!(written(&screen.output).contains("Hello"));
        assert!(screen.is_flushed());
    }

    #[tokio::test]
    async fn each_frame_is_written_once() {
        let mut screen = Screen::new(Vec::new(), VIEWPORT).unwrap();

        for text in ["Hello", "World"] {
            screen.draw(text).unwrap();
            screen.flush().await.unwrap();
        }

        assert_eq!(written(&screen.output).matches("Hello").count(), 1);
    }

    #[tokio::test]
    async fn the_area_is_that_of_the_last_frame() {
        let mut screen = Screen::new(Vec::new(), VIEWPORT).unwrap();

        screen.draw("Hello").unwrap();

        assert_eq!(screen.area(), Rect::new(0, 0, 20, 2));
    }

    #[tokio::test]
    async fn copied_text_goes_out_after_the_frame_still_being_written() {
        let expected = {
            let mut screen = Screen::new(Vec::new(), VIEWPORT).unwrap();
            screen.draw("Hello").unwrap();
            screen.flush().await.unwrap();
            screen.copy_to_clipboard("copied").unwrap();
            screen.flush().await.unwrap();
            screen.output
        };
        let (output, mut terminal) = duplex(4);
        let mut screen = Screen::new(output, VIEWPORT).unwrap();

        screen.draw("Hello").unwrap();
        assert!(screen.flush().now_or_never().is_none());
        screen.copy_to_clipboard("copied").unwrap();

        let mut received = vec![0; expected.len()];
        let (flushed, read) = tokio::join!(screen.flush(), terminal.read_exact(&mut received));
        flushed.unwrap();
        read.unwrap();
        assert_eq!(written(&received), written(&expected));
    }

    fn written(output: &[u8]) -> String {
        String::from_utf8(output.to_vec()).unwrap()
    }
}
