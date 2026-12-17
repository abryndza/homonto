//! What the components of the front end share. A component keeps the clickable parts it drew in
//! its own `Hits`, so a click goes down from parent to child by area. Keys go down the same way
//! until one component says `Handled::Consumed`. Drawing gets a `Clock`, and each animation
//! drawn with it asks for the next redraw.

mod clock;
mod hits;
mod interface;

pub(crate) use clock::Clock;
pub(crate) use hits::{Hits, Part};
pub(crate) use interface::{Animation, Handled, Shown};
