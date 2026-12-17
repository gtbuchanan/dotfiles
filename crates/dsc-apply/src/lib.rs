//! `dsc-apply`'s decisions, kept apart from the processes and services it
//! drives: what a `dsc config set` run changed, how that's reported, and
//! which services it calls for restarting, and the PATH `dsc` searches.

mod apply;
mod changes;
mod restart;
mod search_path;

pub use apply::{Dsc, Error, apply};
pub use changes::{Change, changes};
pub use restart::{Restart, Services, restart};
pub use search_path::search_path;
