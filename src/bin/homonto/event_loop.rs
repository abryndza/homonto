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
    framework::Clock,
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
                app.handle_agent_event(event?);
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
