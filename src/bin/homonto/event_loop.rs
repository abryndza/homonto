use std::{
    error::Error,
    time::{Duration, Instant},
};

use ratatui::layout::Rect;
use tokio::time::{self, Interval, MissedTickBehavior};

use crate::{
    agent::Agent,
    app::{App, Effect},
    terminal::Terminal,
};

/// About 60 frames per second: often enough to look smooth, rare enough that a burst of
/// events costs one draw instead of one per event.
const FRAME_INTERVAL: Duration = Duration::from_millis(16);

/// Runs until the user quits. Draws at most once per frame, and only after something changed
/// or while an animation plays.
pub(crate) async fn run(terminal: &mut Terminal, agent: &mut Agent) -> Result<(), Box<dyn Error>> {
    let mut app = App::default();
    let mut frames = frame_interval();
    let mut dirty = true;
    let mut screen = Rect::default();

    loop {
        tokio::select! {
            input = terminal.next_input() => {
                let Some(input) = input else {
                    return Ok(()); // the terminal is gone
                };
                let effect = app.handle(input?, screen, Instant::now());
                if apply(terminal, agent, effect).await? == Flow::Quit {
                    return Ok(());
                }
                dirty = true;
            }
            event = agent.next_event() => {
                // The history can't show answers yet, so the event has nowhere to go.
                event?;
            }
            now = frames.tick(), if dirty || app.is_animating() => {
                app.advance_animations(now.into_std());
                screen = terminal.draw(&app)?;
                dirty = false;
            }
        }
    }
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
