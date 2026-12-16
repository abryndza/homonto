use std::{
    ops::Range,
    time::{Duration, Instant},
};

use homonto::{
    agent::{Answer, PermissionRequest},
    tool::Preview,
};
use ratatui::{
    style::{Color, Style, Stylize},
    symbols::border,
    text::{Line, Span},
    widgets::{Block, Borders, Padding, Paragraph},
};

use crate::{components::timeline::entry::wrapped, terminal::Input};

/// The user may still be typing when the question appears, and an Enter meant for the chat input
/// must not approve anything.
const QUIET_BEFORE_ENTER: Duration = Duration::from_millis(500);

const YES: &str = " Yes (Enter) ";
const GAP: &str = "  ";
const NO: &str = " No (Esc) ";
const BUTTONS_WIDTH: usize = YES.len() + GAP.len() + NO.len();

/// The bar and the space next to it.
const LEFT_MARGIN: u16 = 2;
const RIGHT_MARGIN: u16 = 1;

/// With a text color of its own, because the one of a light terminal theme would be dark too.
const PANEL: Style = Style::new().fg(Color::Gray).bg(Color::Rgb(28, 28, 28));
const YES_STYLE: Style = Style::new()
    .fg(Color::Rgb(18, 19, 20))
    .bg(Color::Green)
    .bold();
const NO_STYLE: Style = Style::new()
    .fg(Color::White)
    .bg(Color::Rgb(68, 68, 68))
    .bold();
const REMOVED: Style = Style::new()
    .fg(Color::White)
    .bg(Color::Rgb(122, 42, 51))
    .bold();
const ADDED: Style = Style::new()
    .fg(Color::White)
    .bg(Color::Rgb(55, 102, 42))
    .bold();

/// A permission request on the screen, until it has an answer. Dropping it refuses the call.
pub(super) struct Question {
    request: PermissionRequest,
    /// The last key, or the first draw if there was none since. `None` before the first draw.
    quiet_since: Option<Instant>,
}

impl Question {
    pub(super) fn new(request: PermissionRequest) -> Self {
        Self {
            request,
            quiet_since: None,
        }
    }

    /// A panel with a bar on the left. The space above and below the text is made of lines, not of
    /// padding, because padding doesn't scroll.
    pub(super) fn paragraph(&self) -> Paragraph<'_> {
        let mut lines = vec![Line::default()];
        lines.extend(
            title(&self.request.description)
                .lines()
                .map(|line| Line::from(line.to_owned()).white().bold()),
        );
        lines.push(Line::default());

        push_preview(&mut lines, &self.request.preview);

        lines.push(Line::from(vec![
            Span::styled(YES, YES_STYLE),
            GAP.into(),
            Span::styled(NO, NO_STYLE),
        ]));
        lines.push(Line::default());

        let bar = Block::new()
            .borders(Borders::LEFT)
            .border_set(border::Set {
                vertical_left: "▌",
                ..border::PLAIN
            })
            .border_style(Style::new().yellow())
            .padding(Padding::new(LEFT_MARGIN - 1, RIGHT_MARGIN, 0, 0));
        wrapped(lines).block(bar).style(PANEL)
    }

    /// Rows of the paragraph in an area `width` columns wide.
    pub(super) fn height(&self, width: u16) -> usize {
        // `line_count` doesn't take the margins off the width.
        self.paragraph().line_count(text_width(width))
    }

    /// The button at `column` of the question, in the row with `rows_below` rows of the question
    /// under it. `None` when `width` is so small that the buttons wrap.
    pub(super) fn button_at(column: u16, rows_below: usize, width: u16) -> Option<Answer> {
        // One blank line is below the buttons.
        if rows_below != 1 || BUTTONS_WIDTH > usize::from(text_width(width)) {
            return None;
        }

        let column = usize::from(column.checked_sub(LEFT_MARGIN)?);
        let no_start = YES.len() + GAP.len();
        if column < YES.len() {
            Some(Answer::Approved)
        } else if (no_start..BUTTONS_WIDTH).contains(&column) {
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

fn text_width(width: u16) -> u16 {
    width.saturating_sub(LEFT_MARGIN + RIGHT_MARGIN)
}

/// The description as a question: "edit README.md" becomes "Edit README.md?".
fn title(description: &str) -> String {
    let mut rest = description.chars();
    let first = rest.next().into_iter().flat_map(char::to_uppercase);
    first.chain(rest).chain(['?']).collect()
}

/// Adds the preview and a blank line after it, or nothing when there is no preview.
fn push_preview<'a>(lines: &mut Vec<Line<'a>>, preview: &'a Preview) {
    let start = lines.len();
    match preview {
        Preview::Diff { before, after } => push_diff(lines, before, after),
        Preview::Plain(text) => lines.extend(text.lines().map(Line::from)),
        Preview::None => {}
    }
    if lines.len() > start {
        lines.push(Line::default());
    }
}

/// Adds all the old lines, then all the new ones. When they differ in one line, the words changed
/// in it are highlighted.
fn push_diff<'a>(lines: &mut Vec<Line<'a>>, before: &'a str, after: &'a str) {
    let before: Vec<Vec<&str>> = before.lines().map(words).collect();
    let after: Vec<Vec<&str>> = after.lines().map(words).collect();

    let (removed, added) = changed(&before, &after);
    let (removed_words, added_words) = match (before.get(removed.clone()), after.get(added.clone()))
    {
        (Some([old]), Some([new])) => changed(old, new),
        _ => (0..0, 0..0),
    };

    let sides = [
        (before, "- ".red(), REMOVED, removed.start, removed_words),
        (after, "+ ".green(), ADDED, added.start, added_words),
    ];
    for (side, sign, highlight, changed_line, changed_words) in sides {
        lines.extend(side.iter().enumerate().map(|(index, words)| {
            let changed_words = if index == changed_line {
                changed_words.clone()
            } else {
                0..0
            };
            let mut line = Line::from(sign.clone());
            line.extend(highlighted(words, &changed_words, highlight));
            line
        }));
    }
}

/// Each word with the whitespace character after it.
fn words(line: &str) -> Vec<&str> {
    line.split_inclusive(char::is_whitespace).collect()
}

/// What is left of each side without their common start and their common end.
fn changed<T: PartialEq>(before: &[T], after: &[T]) -> (Range<usize>, Range<usize>) {
    let same = |(old, new): &(&T, &T)| old == new;
    let start = before.iter().zip(after).take_while(same).count();
    let end = before
        .iter()
        .skip(start)
        .rev()
        .zip(after.iter().skip(start).rev())
        .take_while(same)
        .count();
    (start..before.len() - end, start..after.len() - end)
}

/// The words with those in `changed` in the style `highlight`, without the space after the last.
fn highlighted<'a>(
    words: &[&'a str],
    changed: &Range<usize>,
    highlight: Style,
) -> impl Iterator<Item = Span<'a>> {
    words.iter().enumerate().flat_map(move |(index, word)| {
        let (word, space) = word.split_at(word.trim_end().len());
        let style = |is_changed| if is_changed { highlight } else { Style::new() };
        let space_is_changed = changed.contains(&index) && index + 1 < changed.end;
        [
            Span::styled(word, style(changed.contains(&index))),
            Span::styled(space, style(space_is_changed)),
        ]
    })
}

#[cfg(test)]
mod tests {
    use crossterm::event::KeyCode;
    use futures_util::FutureExt;
    use ratatui::{buffer::Cell, layout::Rect};
    use tokio::sync::oneshot::Receiver;

    use super::*;
    use crate::test_support::{key, permission_request, render_to_buffer, render_to_text, rows};

    #[test]
    fn a_diff_shows_the_old_and_the_new_text() {
        let question = diff("one\ntwo", "three");

        assert_eq!(
            screen(&question, 9),
            [
                "▌",
                "▌ Edit README.md?",
                "▌",
                "▌ - one",
                "▌ - two",
                "▌ + three",
                "▌",
                "▌  Yes (Enter)    No (Esc)",
                "▌",
            ]
        );
    }

    #[test]
    fn without_a_preview_one_blank_line_separates_the_buttons() {
        let (question, ..) = question_on_screen();

        assert_eq!(
            screen(&question, 5),
            [
                "▌",
                "▌ Edit README.md?",
                "▌",
                "▌  Yes (Enter)    No (Esc)",
                "▌"
            ]
        );
    }

    #[test]
    fn the_bar_is_next_to_wrapped_lines_too() {
        let (request, _answer) = permission_request(
            "edit README.md",
            Preview::Plain("a line too long for the panel".to_owned()),
        );
        let question = Question::new(request);

        assert_eq!(question.height(WIDTH), 8);
        assert_eq!(
            screen(&question, 8).get(3..5),
            Some(
                ["▌ a line too long for the", "▌ panel"]
                    .map(str::to_owned)
                    .as_slice()
            )
        );
    }

    #[test]
    fn a_diff_highlights_only_the_changed_words() {
        let cases = [
            ("is alowed now", "is allowed now", "alowed", "allowed"),
            ("alowed now", "allowed now", "alowed", "allowed"),
            ("is alowed", "is allowed", "alowed", "allowed"),
            ("is now", "is allowed now", "", "allowed"),
            ("is so now", "is now", "so", ""),
            ("a a", "a a a", "", "a"),
            ("żółty kot", "żółta kot", "żółty", "żółta"),
            ("one\r\ntwo\r\n", "one\r\nsix\r\n", "two", "six"),
            ("one\ntwo x\nthree", "one\ntwo y\nthree", "x", "y"),
            ("one\ntwo\nsame", "six\nten\nsame", "", ""),
            ("one\ntwo\nsame", "six\nsame", "", ""),
            ("same", "same", "", ""),
            ("is not so now", "is it now", "not so", "it"),
        ];

        for (before, after, removed, added) in cases {
            let question = diff(before, after);
            let area = Rect::new(0, 0, 40, 14);
            let buffer = render_to_buffer(question.paragraph(), area);
            let highlighted = |style: Style| -> String {
                let cells = buffer.content().iter();
                cells
                    .filter(|cell| Some(cell.bg) == style.bg)
                    .map(Cell::symbol)
                    .collect()
            };

            assert_eq!(highlighted(REMOVED), removed, "{before:?} -> {after:?}");
            assert_eq!(highlighted(ADDED), added, "{before:?} -> {after:?}");
        }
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
        // The margin is columns 0 and 1, " Yes (Enter) " 2 to 14, " No (Esc) " 17 to 26.
        let answers =
            [0, 1, 2, 14, 15, 16, 17, 26, 27].map(|column| Question::button_at(column, 1, WIDTH));

        assert_eq!(
            answers,
            [
                None,
                None,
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

    #[test]
    fn only_the_row_with_the_buttons_answers() {
        let answers = [0, 1, 2].map(|rows_below| Question::button_at(2, rows_below, WIDTH));

        assert_eq!(answers, [None, Some(Answer::Approved), None]);
    }

    /// The buttons and the margins just fit.
    const WIDTH: u16 = 28;

    fn screen(question: &Question, height: u16) -> Vec<String> {
        let screen = render_to_text(question.paragraph(), WIDTH, height);
        rows(&screen, usize::from(WIDTH))
    }

    fn diff(before: &str, after: &str) -> Question {
        let (request, _answer) = permission_request(
            "edit README.md",
            Preview::Diff {
                before: before.to_owned(),
                after: after.to_owned(),
            },
        );
        Question::new(request)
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
