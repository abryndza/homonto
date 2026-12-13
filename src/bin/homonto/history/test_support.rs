use std::{cell::RefCell, collections::BTreeSet};

use ratatui::text::Line;

use crate::{history::History, test_support::render_to_text};

thread_local! {
    /// The first line of each entry wrapped so far.
    static WRAPPED_ENTRIES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

pub(super) fn record_wrapped_entry(first_line: Option<&Line<'_>>) {
    let first_line = first_line.map(ToString::to_string).unwrap_or_default();
    WRAPPED_ENTRIES.with_borrow_mut(|wrapped| wrapped.push(first_line));
}

pub(super) fn history_with_messages(count: usize) -> History {
    let mut history = History::default();
    for number in 0..count {
        history.push_user_message(format!("message {number}"));
    }
    history
}

/// The first line of each entry that `work` wraps, to count its lines or to draw it.
pub(super) fn wrapped_entries_during(work: impl FnOnce()) -> BTreeSet<String> {
    WRAPPED_ENTRIES.with_borrow_mut(Vec::clear);
    work();
    WRAPPED_ENTRIES.take().into_iter().collect()
}

/// The screen's rows without the spaces that pad them to `width`.
pub(super) fn rows(screen: &str, width: usize) -> Vec<String> {
    let characters: Vec<char> = screen.chars().collect();
    characters
        .chunks(width)
        .map(|row| row.iter().collect::<String>().trim_end().to_owned())
        .collect()
}

pub(super) fn render(history: &mut History, height: u16) -> String {
    render_to_text(history, 30, height)
}
