use std::time::{Duration, Instant};

use crate::framework::interface::{Animation, Shown};

/// The time of one frame. Drawing reads `now` from it and tells it when the screen changes on its
/// own, so the event loop draws again only then.
pub(crate) struct Clock {
    /// Frames that loop are counted from here, so a looping animation needs no start of its own.
    epoch: Instant,
    now: Instant,
    next_redraw: Option<Instant>,
}

impl Clock {
    pub(crate) fn new(epoch: Instant, now: Instant) -> Self {
        Self {
            epoch,
            now,
            next_redraw: None,
        }
    }

    pub(crate) fn now(&self) -> Instant {
        self.now
    }

    /// `None` when nothing drawn with this clock changes on its own.
    pub(crate) fn next_redraw(&self) -> Option<Instant> {
        self.next_redraw
    }

    /// The frame of `animation` at the time of this frame. The screen is drawn again when that
    /// frame stops showing.
    pub(crate) fn frame<A: Animation>(&mut self, animation: &A) -> Option<A::Frame> {
        let Shown { frame, until } = animation.frame_at(self.now)?;
        self.redraw_at(until);
        Some(frame)
    }

    /// The one of `frames` that shows now when they loop, each for `period`. The screen is drawn
    /// again when the next one shows. `None` when there are no frames or `period` is zero.
    pub(crate) fn cycle<'a, T>(&mut self, frames: &'a [T], period: Duration) -> Option<&'a T> {
        let period = period.as_nanos();
        let elapsed = self.now.saturating_duration_since(self.epoch).as_nanos();
        let steps = elapsed.checked_div(period)?;
        let index = steps.checked_rem(frames.len() as u128)?;
        let frame = frames.get(usize::try_from(index).ok()?)?;

        let until_next_step = Duration::from_nanos_u128(period - elapsed % period);
        self.redraw_at(self.now + until_next_step);
        Some(frame)
    }

    fn redraw_at(&mut self, at: Instant) {
        self.next_redraw = Some(self.next_redraw.map_or(at, |next| next.min(at)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPINNER: [&str; 3] = ["-", "\\", "|"];
    const STEP: Duration = Duration::from_millis(80);

    /// On for 100 ms, then off for 100 ms.
    struct Blink {
        started: Instant,
    }

    impl Animation for Blink {
        type Frame = &'static str;

        fn frame_at(&self, now: Instant) -> Option<Shown<&'static str>> {
            let on_ends = self.started + ms(100);
            let off_ends = on_ends + ms(100);
            if now < on_ends {
                Some(Shown {
                    frame: "on",
                    until: on_ends,
                })
            } else if now < off_ends {
                Some(Shown {
                    frame: "off",
                    until: off_ends,
                })
            } else {
                None
            }
        }
    }

    #[test]
    fn an_animation_shows_its_frame_and_is_drawn_again_when_the_frame_ends() {
        let start = Instant::now();
        let mut clock = Clock::new(start, start + ms(130));

        let frame = clock.frame(&Blink { started: start });

        assert_eq!(frame, Some("off"));
        assert_eq!(clock.next_redraw(), Some(start + ms(200)));
    }

    #[test]
    fn an_ended_animation_shows_nothing_and_asks_for_no_redraw() {
        let start = Instant::now();
        let mut clock = Clock::new(start, start + ms(200));

        let frame = clock.frame(&Blink { started: start });

        assert_eq!(frame, None);
        assert_eq!(clock.next_redraw(), None);
    }

    #[test]
    fn the_change_that_comes_first_decides_the_next_redraw() {
        let start = Instant::now();
        let mut clock = Clock::new(start, start + ms(50));

        clock.frame(&Blink {
            started: start + ms(20),
        });
        clock.frame(&Blink { started: start });
        clock.frame(&Blink {
            started: start + ms(30),
        });

        assert_eq!(clock.next_redraw(), Some(start + ms(100)));
    }

    #[test]
    fn a_frame_with_nothing_animated_asks_for_no_redraw() {
        let start = Instant::now();

        let clock = Clock::new(start, start + ms(50));

        assert_eq!(clock.next_redraw(), None);
    }

    #[test]
    fn looping_frames_follow_each_other_and_start_over() {
        let epoch = Instant::now();

        let shown = [0, 79, 80, 160, 240].map(|millis| {
            let mut clock = Clock::new(epoch, epoch + ms(millis));
            clock.cycle(&SPINNER, STEP).copied()
        });

        assert_eq!(shown, ["-", "-", "\\", "|", "-"].map(Some));
    }

    #[test]
    fn looping_frames_are_drawn_again_when_the_next_one_shows() {
        let epoch = Instant::now();
        let mut clock = Clock::new(epoch, epoch + ms(100));

        clock.cycle(&SPINNER, STEP);

        assert_eq!(clock.next_redraw(), Some(epoch + ms(160)));
    }

    #[test]
    fn looping_shows_nothing_without_frames_or_time_for_each() {
        let epoch = Instant::now();
        let mut clock = Clock::new(epoch, epoch + ms(100));

        assert_eq!(clock.cycle::<&str>(&[], STEP), None);
        assert_eq!(clock.cycle(&SPINNER, Duration::ZERO), None);
        assert_eq!(clock.next_redraw(), None);
    }

    fn ms(millis: u64) -> Duration {
        Duration::from_millis(millis)
    }
}
