use std::time::Duration;

use ratatui::{style::Stylize, text::Line};

use crate::{components::timeline::one_row::one_row, kit::Clock};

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

    /// One row of `width` columns, with the spinner at the time of `clock`, which then draws
    /// again when the spinner turns. Without a clock the spinner stands still.
    pub(super) fn line(&self, width: u16, clock: Option<&mut Clock>) -> Line<'_> {
        let spinner = clock
            .and_then(|clock| clock.cycle(&SPINNER, FRAME_DURATION))
            .unwrap_or(&SPINNER[0]);
        let title = self.title.as_deref().unwrap_or("Thinking…");
        let free = usize::from(width).saturating_sub("⠋ ".chars().count());
        Line::from(vec![
            spinner.light_magenta(),
            " ".into(),
            one_row(title, free).magenta().italic(),
        ])
    }
}

/// A part starts with its title: `**Title**`, then the text. `None` until the title is whole.
fn title(part: &str) -> Option<&str> {
    let (title, _) = part.strip_prefix("**")?.split_once("**")?;
    Some(title)
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use ratatui::style::Style;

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
        let thinking = Thinking::default();
        let epoch = Instant::now();
        let spinner_at = |millis| {
            let mut clock = Clock::new(epoch, epoch + Duration::from_millis(millis));
            let line = thinking.line(30, Some(&mut clock)).to_string();
            line.chars().next()
        };

        assert_eq!(spinner_at(0), Some('⠋'));
        assert_eq!(spinner_at(79), Some('⠋'));
        assert_eq!(spinner_at(80), Some('⠙'));
        assert_eq!(spinner_at(799), Some('⠏'));
        assert_eq!(spinner_at(800), Some('⠋'));
    }

    #[test]
    fn the_spinner_draws_again_when_it_turns() {
        let thinking = Thinking::default();
        let epoch = Instant::now();
        let mut clock = Clock::new(epoch, epoch + Duration::from_millis(100));

        thinking.line(30, Some(&mut clock));

        assert_eq!(
            clock.next_redraw(),
            Some(epoch + Duration::from_millis(160))
        );
    }

    #[test]
    fn the_spinner_is_light_magenta_and_the_title_magenta_in_italics() {
        let mut thinking = Thinking::default();
        thinking.push_chunk("**Reading**");

        let line = thinking.line(30, None);

        let styles: Vec<Style> = line.spans.iter().map(|span| span.style).collect();
        assert_eq!(styles.first(), Some(&Style::new().light_magenta()));
        assert_eq!(styles.get(2), Some(&Style::new().magenta().italic()));
    }

    fn text(thinking: &Thinking, width: u16) -> String {
        thinking.line(width, None).to_string()
    }
}
