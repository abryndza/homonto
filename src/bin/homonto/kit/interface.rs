use std::time::Instant;

/// Whether a component used an input. A parent offers an input to its children in turn, the
/// modal one first, and stops at the first that consumes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Handled {
    Consumed,
    Ignored,
}

/// Something on screen that changes with time on its own, such as an animation of the horse.
pub(crate) trait Animation {
    type Frame;

    /// The frame that shows at `now`. `None` once the animation has ended.
    fn frame_at(&self, now: Instant) -> Option<Shown<Self::Frame>>;
}

/// A frame of an animation and the moment it stops showing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Shown<F> {
    pub(crate) frame: F,
    pub(crate) until: Instant,
}
