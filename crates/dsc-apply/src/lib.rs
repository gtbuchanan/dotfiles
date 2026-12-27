//! `dsc-apply`'s decisions, kept apart from the processes and services it
//! drives: what a `dsc config set` run changed, how that's reported, which
//! of its trace reaches the user, and which services it calls for
//! restarting.

mod apply;
mod changes;
mod restart;
mod trace;

pub use apply::{Dsc, Error, apply};
pub use changes::{Change, changes};
pub use restart::{Restart, Services, restart};
pub use trace::relayed;
