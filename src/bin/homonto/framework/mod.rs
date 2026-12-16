//! A small framework for the front end, in the style of Elm. A component describes one frame as
//! a tree of `Element`s and says, next to an element, which message a click on it gives. The
//! framework lays the tree out, draws it and remembers where each clickable part landed, so a
//! component never works out where it is on screen.

mod hits;
mod interface;
mod nodes;

#[expect(
    unused_imports,
    reason = "the front end starts to use the framework in the next step"
)]
pub(crate) use interface::{Drawn, Element, HitSink, Ui, column, custom, paragraph, widget};
