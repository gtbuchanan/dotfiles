//! What the `Dotfiles/VSCodeExtension` resource reports while it runs, as
//! data: the binary renders it as text for dsc.

/// One step of a run worth reporting.
#[derive(Debug, PartialEq, Eq)]
pub enum Event {
    /// `code` is about to install `extensions`, which can take minutes.
    Installing { extensions: Vec<String> },
    /// `code` is about to uninstall `extensions`.
    Uninstalling { extensions: Vec<String> },
}
