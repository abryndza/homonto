use std::{
    error::Error,
    io,
    time::{Duration, Instant},
};

use homonto::agent::PermissionRequest;
use ratatui::layout::Rect;
use tokio::sync::mpsc::Receiver;
use tokio::time::{self, Interval, MissedTickBehavior};

use crate::{
    agent::Agent,
    app::{App, Effect},
    terminal::{Input, Terminal},
};

/// About 60 frames per second: often enough to look smooth, rare enough that a burst of
/// events costs one draw instead of one per event.
const FRAME_INTERVAL: Duration = Duration::from_millis(16);

/// Runs until the user quits. Draws at most once per frame, and only after something changed
/// or while an animation plays.
pub(crate) async fn run(
    terminal: &mut Terminal,
    agent: &mut Agent,
    requests: &mut Receiver<PermissionRequest>,
) -> Result<(), Box<dyn Error>> {
    let mut app = App::default();
    let mut frames = frame_interval();
    let mut dirty = true;
    let mut screen = Rect::default();

    loop {
        tokio::select! {
            input = terminal.next_input() => {
                if on_input(terminal, agent, &mut app, input, screen).await? == Flow::Quit {
                    return Ok(());
                }
                dirty = true;
            }
            event = agent.next_event() => {
                app.handle_agent_event(event?);
                dirty = true;
            }
            // The next request waits in the channel, so there is one question at a time.
            Some(request) = requests.recv(), if !app.has_question() => {
                app.open_question(request);
                dirty = true;
            }
            () = app.question_abandoned() => {
                app.close_question();
                dirty = true;
            }
            now = frames.tick(), if dirty || app.is_animating() => {
                screen = on_frame(terminal, &mut app, now.into_std())?;
                dirty = false;
            }
        }
    }
}

async fn on_input(
    terminal: &mut Terminal,
    agent: &Agent,
    app: &mut App,
    input: Option<io::Result<Input>>,
    screen: Rect,
) -> Result<Flow, Box<dyn Error>> {
    let Some(input) = input else {
        return Ok(Flow::Quit); // the terminal is gone
    };
    let effect = app.handle(input?, screen, Instant::now());
    apply(terminal, agent, effect).await
}

/// Returns the area the app was drawn in.
fn on_frame(terminal: &mut Terminal, app: &mut App, now: Instant) -> io::Result<Rect> {
    app.advance_animations(now);
    terminal.draw(&mut *app)
}

/// After a pause the first tick fires at once, then `Delay` keeps the next ones a frame
/// apart instead of catching up with a burst.
fn frame_interval() -> Interval {
    let mut frames = time::interval(FRAME_INTERVAL);
    frames.set_missed_tick_behavior(MissedTickBehavior::Delay);
    frames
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
