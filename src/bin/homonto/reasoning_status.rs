use ratatui::{buffer::Buffer, layout::Rect, text::Line, widgets::Widget};

/// The line above the chat input that shows the model is reasoning: `Thinking…` until the
/// first title, then the title of the latest summary part.
#[derive(Default)]
pub(crate) enum ReasoningStatus {
    #[default]
    Hidden,
    Shown {
        title: Option<String>,
        /// The text of the current part while its title may still be coming.
        part_start: Option<String>,
    },
}

/// What the start of a summary part says about its title.
enum Heading<'a> {
    /// The part may still open with a title.
    Pending,
    Title(&'a str),
    Untitled,
}

impl ReasoningStatus {
    /// Shows `Thinking…` for a new request.
    pub(crate) fn start(&mut self) {
        *self = Self::Shown {
            title: None,
            part_start: None,
        };
    }

    pub(crate) fn start_part(&mut self) {
        match self {
            Self::Hidden => {
                *self = Self::Shown {
                    title: None,
                    part_start: Some(String::new()),
                };
            }
            Self::Shown { part_start, .. } => *part_start = Some(String::new()),
        }
    }

    /// Text past the title is dropped: only the title is shown.
    pub(crate) fn push_chunk(&mut self, text: &str) {
        let Self::Shown { title, part_start } = self else {
            return;
        };
        let Some(start) = part_start else {
            return;
        };

        let searched = start.len();
        start.push_str(text);
        match heading(start, searched) {
            Heading::Pending => {}
            Heading::Title(found) => {
                *title = Some(found.to_owned());
                *part_start = None;
            }
            Heading::Untitled => *part_start = None,
        }
    }

    pub(crate) fn hide(&mut self) {
        *self = Self::Hidden;
    }

    pub(crate) fn height(&self) -> u16 {
        match self {
            Self::Hidden => 0,
            Self::Shown { .. } => 1,
        }
    }
}

/// A title is the text between `**` at the very start of a part. The first `searched` bytes
/// hold no closing `**`, so the search starts at their end, one byte back for a `**` that
/// two chunks split.
fn heading(part_start: &str, searched: usize) -> Heading<'_> {
    match part_start.strip_prefix("**") {
        Some(rest) => {
            let from = rest.floor_char_boundary(searched.saturating_sub("**".len() * 1));
            let (_, unsearched) = rest.split_at(from);
            unsearched.find("**").map_or(Heading::Pending, |end| {
                Heading::Title(rest.split_at(from + end).0)
            })
        }
        None if "**".starts_with(part_start) => Heading::Pending,
        None => Heading::Untitled,
    }
}

impl Widget for &ReasoningStatus {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let ReasoningStatus::Shown { title, .. } = self else {
            return;
        };

        let text = title.as_deref().unwrap_or("Thinking…");
        Line::from_iter(["• ", text]).render(area, buf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::render_to_text;

    #[test]
    fn a_title_closed_in_a_later_chunk_shows_whole() {
        let mut status = ReasoningStatus::default();
        status.start_part();

        status.push_chunk("**Calculating");
        status.push_chunk(" multiplication**\n\nThe user");

        let screen = render_to_text(&status, 40, 1);
        assert!(screen.contains("• Calculating multiplication "), "{screen}");
    }

    #[test]
    fn a_title_whose_closing_stars_two_chunks_split_shows_whole() {
        let mut status = ReasoningStatus::default();
        status.start_part();

        status.push_chunk("**Calc*");
        status.push_chunk("* rest");

        let screen = render_to_text(&status, 40, 1);
        assert!(screen.contains("• Calc "), "{screen}");
    }

    #[test]
    fn a_hidden_status_line_takes_no_row() {
        let mut status = ReasoningStatus::default();
        status.start();

        status.hide();

        assert_eq!(status.height(), 0);
    }
}
