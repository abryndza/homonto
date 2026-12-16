use std::time::Instant;

use ratatui::{
    layout::Rect,
    style::Stylize,
    text::{Line, Span},
};

use crate::components::timeline::banner::{
    animation::{Animation, Overlay, Playback},
    art::{self, MARGIN, STILL, WIDTH},
};

/// Space between the art and the text.
const GAP: &str = "   ";

/// The horse with the app's name next to it. The horse can play an animation.
#[derive(Default)]
pub(crate) struct Banner {
    playback: Option<Playback>,
    random: fastrand::Rng,
}

impl Banner {
    /// Where the horse is, counted from the banner's top left corner.
    pub(crate) const HORSE_AREA: Rect = Rect::new(MARGIN, 1, WIDTH, 4);

    /// Plays one of the animations, each as likely as the others, cutting short one that is
    /// playing.
    pub(crate) fn play_random(&mut self, now: Instant) {
        if let Some(animation) = self.random.choice(Animation::ALL) {
            self.play(animation, now);
        }
    }

    fn play(&mut self, animation: Animation, now: Instant) {
        self.playback = Some(Playback::new(animation, now));
    }

    pub(crate) fn advance(&mut self, now: Instant) {
        if let Some(playback) = &mut self.playback
            && !playback.advance(now)
        {
            self.playback = None;
        }
    }

    pub(crate) fn is_playing(&self) -> bool {
        self.playback.is_some()
    }

    pub(crate) fn lines(&self) -> Vec<Line<'static>> {
        let frame = self.playback.as_ref().and_then(Playback::frame);
        let horse = frame.map_or(&STILL, |frame| frame.horse);
        let overlay = frame.and_then(|frame| frame.overlay.as_ref());

        let text = [
            Line::default(),
            Line::from(vec![
                "homonto".bold(),
                concat!(" v", env!("CARGO_PKG_VERSION")).dark_gray(),
            ]),
            Line::from("an agent harness for LLMs".dark_gray()),
            Line::from("Ctrl+C to quit".dark_gray()),
            Line::default(),
        ];

        art::rows(horse)
            .enumerate()
            .zip(text)
            .map(|((row, mut art), text)| {
                if let Some(overlay) = overlay.filter(|overlay| overlay.row == row) {
                    draw_overlay(&mut art, overlay);
                }
                art.push(GAP.into());
                art.extend(text.spans);
                Line::from(art)
            })
            .collect()
    }
}

fn draw_overlay(row: &mut [Span<'static>], overlay: &Overlay) {
    let cells = row.iter_mut().skip(overlay.column);
    for (cell, character) in cells.zip(overlay.text.chars()) {
        if character != ' ' {
            *cell = Span::styled(String::from(character), overlay.color);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn every_animation_changes_the_horse() {
        let now = Instant::now();
        let still = Banner::default().lines();

        for animation in Animation::ALL {
            let mut banner = Banner::default();
            banner.play(animation, now);

            assert_ne!(banner.lines(), still, "{animation:?} shows the still horse");
        }
    }

    #[test]
    fn play_random_plays_an_animation() {
        let mut banner = Banner::default();

        banner.play_random(Instant::now());

        assert!(banner.is_playing());
    }

    #[test]
    fn an_animation_ends_with_the_still_horse() {
        let now = Instant::now();
        let mut banner = Banner::default();
        banner.play(Animation::Heart, now);

        banner.advance(now + Duration::from_secs(5));

        assert!(!banner.is_playing());
        assert_eq!(banner.lines(), Banner::default().lines());
    }

    #[test]
    fn an_animation_plays_until_its_last_frame_ends() {
        let now = Instant::now();
        let mut banner = Banner::default();
        banner.play(Animation::Snort, now);

        banner.advance(now + Duration::from_millis(500));

        assert!(banner.is_playing());
    }
}
