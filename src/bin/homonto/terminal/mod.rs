//! Everything that talks to the terminal. The rest of the front end sees what the user did
//! as an `Input`, never raw key codes or escape sequences.

mod interface;
mod keymap;
mod modes;

pub(crate) use interface::{Input, Scroll, Terminal};
