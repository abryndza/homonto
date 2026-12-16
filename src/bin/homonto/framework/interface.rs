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

    /// The frame that shows at `now` and the moment it stops showing. `None` once the animation
    /// has ended.
    fn at(&self, now: Instant) -> Option<(Self::Frame, Instant)>;
}
