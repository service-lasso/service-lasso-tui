//! Bounded local viewer over already admitted log rows. No HTTP or execution authority.
mod cache;
pub(crate) mod copy;
pub(crate) mod editor;
pub(crate) mod focus;
mod matching;
mod model;
mod render;
pub(super) use model::{Scope, same as same_row};
