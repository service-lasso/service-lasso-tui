//! Bounded local viewer over already admitted log rows. No HTTP or execution authority.
mod cache;
mod copy;
mod editor;
mod focus;
mod matching;
mod model;
mod render;
pub(super) use matching::{Query, display_text};
pub(super) use model::{Merge, Scope, Segment};
