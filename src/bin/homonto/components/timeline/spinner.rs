use std::time::Duration;

use crate::kit::Clock;

const FRAMES: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
const FRAME_DURATION: Duration = Duration::from_millis(80);

/// The columns the spinner takes.
pub(super) const WIDTH: usize = 1;

/// The frame of the spinner at the time of `clock`, which then draws again when the spinner turns.
/// Without a clock the spinner stands still.
pub(super) fn spinner(clock: Option<&mut Clock>) -> &'static str {
    clock
        .and_then(|clock| clock.cycle(&FRAMES, FRAME_DURATION))
        .unwrap_or(&FRAMES[0])
}
