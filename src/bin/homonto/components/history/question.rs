use std::time::{Duration, Instant};

use homonto::{
    agent::{Answer, PermissionRequest},
    tool::Preview,
};
use ratatui::{
    style::{Color, Style, Stylize},
    text::Line,
    widgets::Paragraph,
};

use crate::{components::history::entry::wrapped, terminal::Input};

/// The user may still be typing when the question appears, and an Enter meant for the chat input
/// must not approve anything.
const QUIET_BEFORE_ENTER: Duration = Duration::from_millis(500);

const YES: &str = "Yes (Enter)";
const GAP: &str = "   ";
const NO: &str = "No (Esc)";

/// With a text color of its own, because the one of a light terminal theme would be dark too.
const PANEL: Style = Style::new().fg(Color::White).bg(Color::Indexed(238));

/// A permission request on the screen, until it has an answer. Dropping it refuses the call.
pub(super) struct Question {
    request: PermissionRequest,
    /// The last key, or the first draw if there was none since. `None` before the first draw.
    quiet_since: Option<Instant>,
}

impl Question {
    pub(super) const BUTTONS_WIDTH: usize = YES.len() + GAP.len() + NO.len();

    pub(super) fn new(request: PermissionRequest) -> Self {
        Self {
            request,
            quiet_since: None,
        }
    }

    /// For an area `width` columns wide. The buttons are the last line.
    pub(super) fn paragraph(&self, width: u16) -> Paragraph<'_> {
        let mut lines = vec![Line::from("▔".repeat(usize::from(width)).yellow())];
        lines.extend(
            self.request
                .description
                .lines()
                .map(Line::from)
                .map(Line::bold),
        );
        lines.push(Line::default());

        push_preview(&mut lines, &self.request.preview);

        lines.push(Line::from(vec![YES.bold(), GAP.into(), NO.bold()]));
        wrapped(lines).style(PANEL)
    }

    /// The button at `column` of the line with the buttons.
    pub(super) fn button_at(column: usize) -> Option<Answer> {
        let no_start = YES.len() + GAP.len();
        if column < YES.len() {
            Some(Answer::Approved)
        } else if (no_start..Self::BUTTONS_WIDTH).contains(&column) {
            Some(Answer::Refused)
        } else {
            None
        }
    }

    /// Call it before each draw: the first one starts the wait before Enter works.
    pub(super) fn advance(&mut self, now: Instant) {
        self.quiet_since.get_or_insert(now);
    }

    /// Finishes when nobody waits for the answer any more. Dropping the future loses nothing.
    pub(super) async fn abandoned(&mut self) {
        self.request.reply.closed().await;
    }

    /// Returns the question if it still has no answer.
    pub(super) fn handle(mut self, input: &Input, now: Instant) -> Option<Self> {
        if *input == Input::Cancel {
            self.answer(Answer::Refused);
            return None;
        }
        if *input == Input::Submit && self.was_quiet_until(now) {
            self.answer(Answer::Approved);
            return None;
        }

        // Before the first draw there is no wait to start over.
        self.quiet_since = self.quiet_since.map(|_| now);
        Some(self)
    }

    pub(super) fn answer(self, answer: Answer) {
        // `Err` means that the call has just been aborted, so there is nothing left to answer.
        self.request.reply.send(answer).ok();
    }

    fn was_quiet_until(&self, now: Instant) -> bool {
        self.quiet_since
            .is_some_and(|since| now.duration_since(since) >= QUIET_BEFORE_ENTER)
    }
}

/// Adds the preview and a blank line after it, or nothing when there is no preview.
fn push_preview<'a>(lines: &mut Vec<Line<'a>>, preview: &'a Preview) {
    let start = lines.len();
    match preview {
        Preview::Diff { before, after } => {
            lines.push(Line::from("Old:".gray()));
            lines.extend(before.lines().map(Line::from));
            lines.push(Line::from("New:".gray()));
            lines.extend(after.lines().map(Line::from));
        }
        Preview::Plain(text) => lines.extend(text.lines().map(Line::from)),
        Preview::None => {}
    }
    if lines.len() > start {
        lines.push(Line::default());
    }
}

#[cfg(test)]
mod tests {
    use crossterm::event::KeyCode;
    use futures_util::FutureExt;
    use tokio::sync::oneshot::Receiver;

    use super::*;
    use crate::test_support::{key, permission_request, render_to_text, rows};

    #[test]
    fn a_diff_shows_the_old_and_the_new_text() {
        let (request, _answer) = permission_request(
            "edit README.md",
            Preview::Diff {
                before: "one\ntwo".to_owned(),
                after: "three".to_owned(),
            },
        );

        let question = Question::new(request);

        assert_eq!(
            screen(&question, 10),
            [
                BAR,
                "edit README.md",
                "",
                "Old:",
                "one",
                "two",
                "New:",
                "three",
                "",
                "Yes (Enter)   No (Esc)",
            ]
        );
    }

    #[test]
    fn without_a_preview_one_blank_line_separates_the_buttons() {
        let (request, _answer) = permission_request("edit README.md", Preview::None);

        let question = Question::new(request);

        assert_eq!(
            screen(&question, 4),
            [BAR, "edit README.md", "", "Yes (Enter)   No (Esc)"]
        );
    }

    #[test]
    fn enter_approves() {
        let (question, mut answer, drawn) = question_on_screen();

        let question = question.handle(&Input::Submit, drawn + milliseconds(500));

        assert!(question.is_none());
        assert_eq!(answer.try_recv(), Ok(Answer::Approved));
    }

    #[test]
    fn enter_right_after_the_question_appears_answers_nothing() {
        let (question, mut answer, drawn) = question_on_screen();

        let question = question.handle(&Input::Submit, drawn + milliseconds(499));

        assert!(question.is_some());
        assert!(answer.try_recv().is_err());
    }

    #[test]
    fn a_key_starts_the_wait_over() {
        let (question, mut answer, drawn) = question_on_screen();
        let letter = Input::Key(key(KeyCode::Char('a')));

        let question = question
            .handle(&letter, drawn + milliseconds(400))
            .and_then(|question| question.handle(&Input::Submit, drawn + milliseconds(800)))
            .expect("the letter started the wait over");
        assert!(answer.try_recv().is_err());

        let question = question.handle(&Input::Submit, drawn + milliseconds(1300));
        assert!(question.is_none());
        assert_eq!(answer.try_recv(), Ok(Answer::Approved));
    }

    #[test]
    fn an_early_enter_starts_the_wait_over() {
        let (question, mut answer, drawn) = question_on_screen();

        let question = question
            .handle(&Input::Submit, drawn + milliseconds(300))
            .and_then(|question| question.handle(&Input::Submit, drawn + milliseconds(700)));

        assert!(question.is_some());
        assert!(answer.try_recv().is_err());
    }

    #[test]
    fn escape_refuses_at_once() {
        let (question, mut answer, drawn) = question_on_screen();

        let question = question.handle(&Input::Cancel, drawn);

        assert!(question.is_none());
        assert_eq!(answer.try_recv(), Ok(Answer::Refused));
    }

    #[test]
    fn the_question_is_abandoned_once_nobody_waits_for_the_answer() {
        let (mut question, answer, _drawn) = question_on_screen();
        assert!(question.abandoned().now_or_never().is_none());

        drop(answer);

        assert!(question.abandoned().now_or_never().is_some());
    }

    #[test]
    fn each_button_answers_in_all_its_cells_and_nowhere_else() {
        // "Yes (Enter)" is columns 0 to 10, then 3 spaces, then "No (Esc)" is 14 to 21.
        let answers: Vec<Option<Answer>> =
            [0, 10, 11, 13, 14, 21, 22].map(Question::button_at).into();

        assert_eq!(
            answers,
            [
                Some(Answer::Approved),
                Some(Answer::Approved),
                None,
                None,
                Some(Answer::Refused),
                Some(Answer::Refused),
                None,
            ]
        );
    }

    const WIDTH: u16 = 24;
    const BAR: &str = "▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔";

    fn screen(question: &Question, height: u16) -> Vec<String> {
        let screen = render_to_text(question.paragraph(WIDTH), WIDTH, height);
        rows(&screen, usize::from(WIDTH))
    }

    /// The question, where its answer arrives, and when it was first drawn.
    fn question_on_screen() -> (Question, Receiver<Answer>, Instant) {
        let (request, answer) = permission_request("edit README.md", Preview::None);
        let mut question = Question::new(request);
        let drawn = Instant::now();
        question.advance(drawn);
        (question, answer, drawn)
    }

    fn milliseconds(count: u64) -> Duration {
        Duration::from_millis(count)
    }
}
