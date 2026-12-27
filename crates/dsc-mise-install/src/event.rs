//! What the `Dotfiles/MiseInstall` resource reports while it runs, as data:
//! the binary renders it as text for dsc.

/// One step of a run worth reporting.
#[derive(Debug, PartialEq, Eq)]
pub enum Event {
    /// mise is about to install `tools`, each as `tool@version`, which can
    /// take minutes.
    Installing { tools: Vec<String> },
}
