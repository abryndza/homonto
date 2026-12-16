use std::time::{Duration, Instant};

use ratatui::{style::Stylize, text::Line};

use crate::components::timeline::one_row::one_row;

const SPINNER: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
const FRAME_DURATION: Duration = Duration::from_millis(80);

/// Shows that the model works while it has nothing else to show: a spinner and the title of the
/// newest part of its reasoning summary.
#[derive(Default)]
pub(super) struct Thinking {
    /// `None` until the first title is whole.
    title: Option<String>,
    /// The text of the newest part so far.
    part: String,
    /// When the first frame was drawn.
    started: Option<Instant>,
    elapsed: Duration,
}

impl Thinking {
    /// The old title stays until the one of the new part is whole.
    pub(super) fn start_part(&mut self) {
        self.part.clear();
    }

    pub(super) fn push_chunk(&mut self, chunk: &str) {
        self.part.push_str(chunk);
        if let Some(title) = title(&self.part) {
            self.title = Some(title.to_owned());
        }
    }

    pub(super) fn advance(&mut self, now: Instant) {
        let started = *self.started.get_or_insert(now);
        self.elapsed = now.duration_since(started);
    }

    /// One row of `width` columns.
    pub(super) fn line(&self, width: u16) -> Line<'_> {
        let spinner = self.spinner();
        let title = self.title.as_deref().unwrap_or("Thinking…");
        let free = usize::from(width).saturating_sub("⠋ ".chars().count());
        Line::from(vec![
            spinner.yellow(),
            " ".into(),
            one_row(title, free).dark_gray(),
        ])
    }

    fn spinner(&self) -> &'static str {
        let frames = self.elapsed.as_millis() / FRAME_DURATION.as_millis();
        let frames = usize::try_from(frames).unwrap_or_default();
        SPINNER
            .get(frames % SPINNER.len())
            .copied()
            .unwrap_or_default()
    }
}

/// A part starts with its title: `**Title**`, then the text. `None` until the title is whole.
fn title(part: &str) -> Option<&str> {
    let (title, _) = part.strip_prefix("**")?.split_once("**")?;
    Some(title)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_thinking_until_the_title_is_whole() {
        let mut thinking = Thinking::default();
        assert_eq!(text(&thinking, 30), "⠋ Thinking…");

        thinking.start_part();
        thinking.push_chunk("**Reading the");
        assert_eq!(text(&thinking, 30), "⠋ Thinking…");

        thinking.push_chunk(" manifest**\n\nThe user");
        assert_eq!(text(&thinking, 30), "⠋ Reading the manifest");
    }

    #[test]
    fn the_text_after_the_title_changes_nothing() {
        let mut thinking = Thinking::default();

        thinking.push_chunk("**Reading**\n\nThis is ");
        thinking.push_chunk("**important**.");

        assert_eq!(text(&thinking, 30), "⠋ Reading");
    }

    #[test]
    fn a_part_without_a_title_still_says_thinking() {
        let mut thinking = Thinking::default();

        thinking.push_chunk("This is **important**.");

        assert_eq!(text(&thinking, 30), "⠋ Thinking…");
    }

    #[test]
    fn the_title_stays_until_the_next_one_is_whole() {
        let mut thinking = Thinking::default();
        thinking.push_chunk("**Reading**\n\nFirst.");

        thinking.start_part();
        thinking.push_chunk("**Answer");
        assert_eq!(text(&thinking, 30), "⠋ Reading");

        thinking.push_chunk("ing**");
        assert_eq!(text(&thinking, 30), "⠋ Answering");
    }

    #[test]
    fn a_long_title_is_cut_to_one_row() {
        let mut thinking = Thinking::default();

        thinking.push_chunk("**Calculating multiplication**");

        assert_eq!(text(&thinking, 14), "⠋ Calculating…");
    }

    #[test]
    fn the_spinner_turns_and_starts_over() {
        let mut thinking = Thinking::default();
        let now = Instant::now();
        let mut spinner_at = |millis| {
            thinking.advance(now + Duration::from_millis(millis));
            thinking.spinner()
        };

        assert_eq!(spinner_at(0), "⠋");
        assert_eq!(spinner_at(79), "⠋");
        assert_eq!(spinner_at(80), "⠙");
        assert_eq!(spinner_at(799), "⠏");
        assert_eq!(spinner_at(800), "⠋");
    }

    fn text(thinking: &Thinking, width: u16) -> String {
        thinking.line(width).to_string()
    }
}
