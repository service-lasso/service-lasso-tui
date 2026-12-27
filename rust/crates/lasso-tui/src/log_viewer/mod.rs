//! Bounded local viewer over already admitted log rows. No HTTP or execution authority.
mod matching;
mod model;
pub(super) use matching::{Query, display_text};
pub(super) use model::{Merge, Scope, Segment};
