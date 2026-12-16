//! `dsc-apply`'s decisions, kept apart from the process it drives: what a
//! `dsc config set` run changed, and how that's reported.

mod apply;
mod changes;

pub use apply::{Dsc, Error, apply};
pub use changes::{Change, changes};
