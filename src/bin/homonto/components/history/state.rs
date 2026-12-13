//! What the history holds and how it changes. How it looks is up to `HistoryView`.

use std::time::Instant;

use ratatui::{
    buffer::Buffer,
    layout::{Position, Rect},
    widgets::Widget,
};

use crate::components::history::{banner::Banner, view::HistoryView};

/// The banner, then the messages.
#[derive(Default)]
pub(crate) struct History {
    banner: Banner,
    user_messages: Vec<String>,
}

impl History {
    pub(crate) fn push_user_message(&mut self, text: String) {
        self.user_messages.push(text);
    }

    /// `area` is where the history was last drawn. A click on the banner horse plays one of
    /// its animations.
    pub(crate) fn click(&mut self, position: Position, area: Rect, now: Instant) {
        let horse = self.view().horse_area(area);
        if horse.is_some_and(|horse| horse.contains(position)) {
            self.banner.play_random(now);
        }
    }

    pub(crate) fn advance_animations(&mut self, now: Instant) {
        self.banner.advance(now);
    }

    pub(crate) fn is_animating(&self) -> bool {
        self.banner.is_playing()
    }

    fn view(&self) -> HistoryView<'_> {
        HistoryView {
            banner: &self.banner,
            user_messages: &self.user_messages,
        }
    }
}

impl Widget for &History {
    fn render(self, area: Rect, buf: &mut Buffer) {
        self.view().render(area, buf);
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    /// Not at the top left corner, so a click has to count from where the history is.
    const AREA: Rect = Rect::new(5, 2, 60, 12);
    const HORSE: Position = Position::new(11, 5);

    #[test]
    fn clicking_the_horse_plays_an_animation_until_it_ends() {
        let mut history = History::default();
        let now = Instant::now();

        history.click(HORSE, AREA, now);
        assert!(history.is_animating());

        history.advance_animations(now + Duration::from_secs(5));
        assert!(!history.is_animating());
    }

    #[test]
    fn clicking_where_the_horse_was_does_nothing_after_it_scrolled_away() {
        let mut history = History::default();
        for number in 0..10 {
            history.push_user_message(format!("message {number}"));
        }

        history.click(HORSE, AREA, Instant::now());

        assert!(!history.is_animating());
    }
}
