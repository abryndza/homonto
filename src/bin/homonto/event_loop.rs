use std::{
    error::Error,
    future::pending,
    io,
    time::{Duration, Instant},
};

use homonto::agent::PermissionRequest;
use tokio::sync::mpsc::Receiver;
use tokio::time;

use crate::{
    agent::Agent,
    app::{App, Effect},
    kit::Clock,
    terminal::{Input, Terminal},
};

/// About 60 frames per second: often enough to look smooth, rare enough that a burst of
/// events costs one draw instead of one per event.
const FRAME_INTERVAL: Duration = Duration::from_millis(16);

/// Runs until the user quits. Draws at most once per frame, and only after something changed
/// or when an animation moves.
pub(crate) async fn run(
    terminal: &mut Terminal,
    agent: &mut Agent,
    requests: &mut Receiver<PermissionRequest>,
) -> Result<(), Box<dyn Error>> {
    let mut app = App::default();
    let mut frames = Frames::new(Instant::now());

    loop {
        tokio::select! {
            input = terminal.next_input() => {
                if on_input(terminal, agent, &mut app, input).await? == Flow::Quit {
                    return Ok(());
                }
                frames.changed();
            }
            event = agent.next_event() => {
                app.handle_agent_event(event?, Instant::now());
                frames.changed();
            }
            // The next request waits in the channel, so there is one question at a time.
            Some(request) = requests.recv(), if !app.has_question() => {
                app.open_question(request);
                frames.changed();
            }
            () = app.question_abandoned() => {
                app.close_question();
                frames.changed();
            }
            () = frames.due() => on_frame(terminal, &mut app, &mut frames)?,
        }
    }
}

async fn on_input(
    terminal: &mut Terminal,
    agent: &Agent,
    app: &mut App,
    input: Option<io::Result<Input>>,
) -> Result<Flow, Box<dyn Error>> {
    let Some(input) = input else {
        return Ok(Flow::Quit); // the terminal is gone
    };
    let effect = app.handle(input?, Instant::now());
    apply(terminal, agent, effect).await
}

fn on_frame(terminal: &mut Terminal, app: &mut App, frames: &mut Frames) -> io::Result<()> {
    let now = Instant::now();
    let mut clock = Clock::new(frames.epoch, now);
    terminal.draw(|area, buf| app.draw(area, buf, &mut clock))?;
    frames.drawn(now, clock.next_redraw());
    Ok(())
}

/// When the screen is drawn next.
struct Frames {
    /// Animations that loop count their frames from here.
    epoch: Instant,
    last_drawn: Instant,
    /// `None` while nothing has to be drawn.
    next: Option<Instant>,
}

impl Frames {
    /// The first frame is drawn at once.
    fn new(now: Instant) -> Self {
        Self {
            epoch: now,
            last_drawn: now,
            next: Some(now),
        }
    }

    /// Something changed, so it is drawn in the next frame. A burst of changes costs one draw.
    fn changed(&mut self) {
        let next_frame = self.last_drawn + FRAME_INTERVAL;
        self.next = Some(self.next.map_or(next_frame, |next| next.min(next_frame)));
    }

    /// `next_redraw` is when what was just drawn moves on its own, as the clock of the frame
    /// says.
    fn drawn(&mut self, now: Instant, next_redraw: Option<Instant>) {
        self.last_drawn = now;
        self.next = next_redraw;
    }

    /// Finishes when it is time to draw; never while nothing has to be drawn.
    async fn due(&self) {
        match self.next {
            Some(at) => time::sleep_until(at.into()).await,
            None => pending().await,
        }
    }
}

#[derive(PartialEq, Eq)]
enum Flow {
    Continue,
    Quit,
}

async fn apply(
    terminal: &mut Terminal,
    agent: &Agent,
    effect: Option<Effect>,
) -> Result<Flow, Box<dyn Error>> {
    match effect {
        Some(Effect::Quit) => return Ok(Flow::Quit),
        Some(Effect::CopyToClipboard(text)) => terminal.copy_to_clipboard(&text)?,
        Some(Effect::SendMessage(text)) => agent.send_message(text).await?,
        Some(Effect::Cancel) => agent.cancel().await?,
        None => {}
    }
    Ok(Flow::Continue)
}

#[cfg(test)]
mod tests {
    use futures_util::FutureExt;

    use super::*;

    #[test]
    fn nothing_is_due_while_nothing_has_to_be_drawn() {
        let now = Instant::now();
        let mut frames = Frames::new(now);
        frames.drawn(now, None);

        assert!(frames.due().now_or_never().is_none());
    }

    #[tokio::test]
    async fn a_frame_is_due_once_its_time_has_come() {
        let frames = Frames::new(Instant::now());

        let due = time::timeout(Duration::from_secs(5), frames.due()).await;

        assert!(due.is_ok());
    }

    #[test]
    fn the_first_frame_is_drawn_at_once() {
        let now = Instant::now();

        assert_eq!(Frames::new(now).next, Some(now));
    }

    #[test]
    fn nothing_is_drawn_while_nothing_changes_or_moves() {
        let now = Instant::now();
        let mut frames = Frames::new(now);

        frames.drawn(now, None);

        assert_eq!(frames.next, None);
    }

    #[test]
    fn a_change_is_drawn_one_frame_after_the_last_draw() {
        let now = Instant::now();
        let mut frames = Frames::new(now);
        frames.drawn(now, None);

        frames.changed();
        frames.changed();

        assert_eq!(frames.next, Some(now + FRAME_INTERVAL));
    }

    #[test]
    fn a_change_does_not_put_off_an_animation_that_moves_sooner() {
        let now = Instant::now();
        let mut frames = Frames::new(now);
        let animation_moves = now + Duration::from_millis(5);
        frames.drawn(now, Some(animation_moves));

        frames.changed();

        assert_eq!(frames.next, Some(animation_moves));
    }

    #[test]
    fn an_animation_that_moves_later_waits_for_the_change_to_be_drawn_first() {
        let now = Instant::now();
        let mut frames = Frames::new(now);
        frames.drawn(now, Some(now + Duration::from_secs(1)));

        frames.changed();

        assert_eq!(frames.next, Some(now + FRAME_INTERVAL));
    }
}
