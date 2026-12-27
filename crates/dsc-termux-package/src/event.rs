//! What the `Dotfiles.Termux/Package` resource reports while it runs, as
//! data: the binary renders it as text for dsc.

/// One step of a run worth reporting.
#[derive(Debug, PartialEq, Eq)]
pub enum Event {
    /// pkg is about to install `packages`, which can take minutes.
    Installing { packages: Vec<String> },
}
