//! What the `Dotfiles/FilePurge` resource reports while it runs, as data:
//! the binary renders it as text for dsc.

use std::path::PathBuf;

/// One step of a run worth reporting.
#[derive(Debug, PartialEq, Eq)]
pub enum Event {
    /// The system refused to let `set` delete the file at `path`, which
    /// stays.
    Refused { path: PathBuf },
}
