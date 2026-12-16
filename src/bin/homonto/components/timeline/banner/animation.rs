//! Short animations of the banner horse.

use std::time::{Duration, Instant};

use ratatui::style::Color;

use crate::{
    components::timeline::banner::art::{BLINK, EAR_TWITCH, HEAD_UP, Horse, STILL},
    framework,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Animation {
    /// The ear twitches, then the eye blinks.
    Wink,
    /// The horse blinks and a heart floats up above its head.
    Heart,
    /// The head goes up and a puff leaves the nostrils.
    Snort,
}

impl Animation {
    pub(super) const ALL: [Self; 3] = [Self::Wink, Self::Heart, Self::Snort];

    fn frames(self) -> &'static [Frame] {
        match self {
            Self::Wink => &WINK,
            Self::Heart => &HEART,
            Self::Snort => &SNORT,
        }
    }
}

pub(super) struct Frame {
    pub(super) horse: &'static Horse,
    pub(super) overlay: Option<Overlay>,
    duration: Duration,
}

/// Text drawn over the art. `row` and `column` count cells from the art's top left corner,
/// margin included.
pub(super) struct Overlay {
    pub(super) row: usize,
    pub(super) column: usize,
    pub(super) text: &'static str,
    pub(super) color: Color,
}

const HEART_RED: Color = Color::Rgb(225, 70, 80);
const PUFF_GREY: Color = Color::Rgb(170, 170, 170);

const WINK: [Frame; 3] = [
    frame(&EAR_TWITCH, 120),
    frame(&STILL, 100),
    frame(&BLINK, 140),
];

const HEART: [Frame; 4] = [
    frame(&BLINK, 120),
    with_overlay(&BLINK, 150, overlay(1, 10, "♥", HEART_RED)),
    with_overlay(&STILL, 300, overlay(0, 10, "♥", HEART_RED)),
    with_overlay(&STILL, 200, overlay(0, 11, "♡", HEART_RED)),
];

const SNORT: [Frame; 6] = [
    frame(&HEAD_UP, 120),
    with_overlay(&STILL, 90, overlay(4, 2, "·", PUFF_GREY)),
    with_overlay(&STILL, 90, overlay(4, 1, "∘·", PUFF_GREY)),
    with_overlay(&STILL, 110, overlay(4, 0, "°∘·", PUFF_GREY)),
    with_overlay(&STILL, 110, overlay(4, 0, "° ∘", PUFF_GREY)),
    with_overlay(&STILL, 110, overlay(4, 0, "°", PUFF_GREY)),
];

const fn frame(horse: &'static Horse, millis: u64) -> Frame {
    Frame {
        horse,
        overlay: None,
        duration: Duration::from_millis(millis),
    }
}

const fn with_overlay(horse: &'static Horse, millis: u64, overlay: Overlay) -> Frame {
    Frame {
        overlay: Some(overlay),
        ..frame(horse, millis)
    }
}

const fn overlay(row: usize, column: usize, text: &'static str, color: Color) -> Overlay {
    Overlay {
        row,
        column,
        text,
        color,
    }
}

/// An animation and when it started.
pub(super) struct Playback {
    frames: &'static [Frame],
    started: Instant,
}

impl Playback {
    pub(super) fn new(animation: Animation, now: Instant) -> Self {
        Self {
            frames: animation.frames(),
            started: now,
        }
    }
}

impl framework::Animation for Playback {
    type Frame = &'static Frame;

    fn at(&self, now: Instant) -> Option<(&'static Frame, Instant)> {
        let mut frame_ends = self.started;
        self.frames.iter().find_map(|frame| {
            frame_ends += frame.duration;
            (now < frame_ends).then_some((frame, frame_ends))
        })
    }
}
