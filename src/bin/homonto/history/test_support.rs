use crate::{history::History, test_support::render_to_text};

pub(super) fn history_with_messages(count: usize) -> History {
    let mut history = History::default();
    for number in 0..count {
        history.push_user_message(format!("message {number}"));
    }
    history
}

/// The screen's rows without the spaces that pad them to `width`.
pub(super) fn rows(screen: &str, width: usize) -> Vec<String> {
    let characters: Vec<char> = screen.chars().collect();
    characters
        .chunks(width)
        .map(|row| row.iter().collect::<String>().trim_end().to_owned())
        .collect()
}

pub(super) fn render(history: &History, height: u16) -> String {
    render_to_text(history, 30, height)
}
