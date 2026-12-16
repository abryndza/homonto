//! Pieces of the front end that know nothing about the agent: a list that scrolls from its
//! bottom, and text that fits a width.

mod scroll_list;
mod text;

pub(crate) use scroll_list::{Items, ScrollList};
pub(crate) use text::{one_row, render_in, wrapped};
