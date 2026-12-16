use std::time::Instant;

use ratatui::{
    layout::Rect,
    style::Stylize,
    text::{Line, Span},
};

use crate::{
    components::timeline::banner::{
        animation::{Animation, Overlay, Playback},
        art::{self, MARGIN, STILL, WIDTH},
    },
    framework::Clock,
};

/// Space between the art and the text.
const GAP: &str = "   ";

/// The horse with the app's name next to it. The horse can play an animation.
#[derive(Default)]
pub(crate) struct Banner {
    playback: Option<Playback>,
    random: fastrand::Rng,
}

/// Where the horse is, counted from the banner's top left corner.
const HORSE_AREA: Rect = Rect::new(MARGIN, 1, WIDTH, 4);

impl Banner {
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

    /// Where the horse is in the banner's own rows and columns, in an area `width` columns wide.
    /// `None` when the banner wraps there.
    pub(crate) fn horse_area(&self, width: u16) -> Option<Rect> {
        let banner_width = self.lines(None).iter().map(Line::width).max();
        (banner_width <= Some(usize::from(width))).then_some(HORSE_AREA)
    }

    /// The banner at the time of `clock`, which then draws again when the horse moves. Without a
    /// clock the horse stands still, in as many rows.
    pub(crate) fn lines(&self, clock: Option<&mut Clock>) -> Vec<Line<'static>> {
        let frame = (self.playback.as_ref())
            .zip(clock)
            .and_then(|(playback, clock)| clock.frame(playback));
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
        let still = Banner::default().lines(None);

        for animation in Animation::ALL {
            let mut banner = Banner::default();
            banner.play(animation, now);

            let (lines, _) = lines_at(&banner, now, now);
            assert_ne!(lines, still, "{animation:?} shows the still horse");
        }
    }

    #[test]
    fn play_random_plays_an_animation() {
        let now = Instant::now();
        let mut banner = Banner::default();

        banner.play_random(now);

        let (lines, next_redraw) = lines_at(&banner, now, now);
        assert_ne!(lines, Banner::default().lines(None));
        assert!(next_redraw.is_some());
    }

    #[test]
    fn an_animation_ends_with_the_still_horse() {
        let now = Instant::now();
        let mut banner = Banner::default();
        banner.play(Animation::Heart, now);

        let (lines, next_redraw) = lines_at(&banner, now, now + Duration::from_secs(5));

        assert_eq!(lines, Banner::default().lines(None));
        assert_eq!(next_redraw, None);
    }

    #[test]
    fn an_animation_draws_again_when_its_frame_ends() {
        let now = Instant::now();
        let mut banner = Banner::default();
        banner.play(Animation::Snort, now);

        // The frames of the snort end at 120, 210, 300, 410, 520 and 630 ms.
        let (_, next_redraw) = lines_at(&banner, now, now + Duration::from_millis(500));

        assert_eq!(next_redraw, Some(now + Duration::from_millis(520)));
    }

    #[test]
    fn the_next_frame_shows_the_moment_one_ends() {
        let now = Instant::now();
        let mut banner = Banner::default();
        banner.play(Animation::Snort, now);

        let (_, next_redraw) = lines_at(&banner, now, now + Duration::from_millis(120));

        assert_eq!(next_redraw, Some(now + Duration::from_millis(210)));
    }

    #[test]
    fn the_horse_can_be_clicked_only_where_the_banner_does_not_wrap() {
        let banner = Banner::default();
        let width = banner
            .lines(None)
            .iter()
            .map(Line::width)
            .max()
            .unwrap_or_default();
        let width = u16::try_from(width).unwrap();

        assert_eq!(banner.horse_area(width), Some(HORSE_AREA));
        assert_eq!(banner.horse_area(width - 1), None);
    }

    /// The lines at `now`, and when the banner asks to be drawn again.
    fn lines_at(
        banner: &Banner,
        epoch: Instant,
        now: Instant,
    ) -> (Vec<Line<'static>>, Option<Instant>) {
        let mut clock = Clock::new(epoch, now);
        let lines = banner.lines(Some(&mut clock));
        (lines, clock.next_redraw())
    }
}
