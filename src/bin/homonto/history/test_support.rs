use crate::{history::History, test_support::render_to_text};

pub(super) fn history_with_messages(count: usize) -> History {
    let mut history = History::default();
    for number in 0..count {
        history.push_user_message(format!("message {number}"));
    }
    history
}

pub(super) fn render(history: &mut History, height: u16) -> String {
    render_to_text(history, 30, height)
}
