//! What the `Dotfiles.Windows/VSComponents` resource reports while it runs,
//! as data: the binary renders it as text for dsc.

/// One step of a run worth reporting.
#[derive(Debug, PartialEq, Eq)]
pub enum Event {
    /// The installer is about to add `components`, which can take minutes.
    Installing { components: Vec<String> },
    /// The installer is about to remove `components`.
    Uninstalling { components: Vec<String> },
    /// The installer changed the components, which take effect after a
    /// restart.
    RebootRequired,
}
