//! What the `Dotfiles/WinGetPackage` resource reports while it runs, as
//! data: the binary renders it as text for dsc.

/// One step of a run worth reporting.
#[derive(Debug, PartialEq, Eq)]
pub enum Event {
    /// winget is about to import `packages`, by ID, which can take minutes.
    Installing { packages: Vec<String> },
    /// winget is about to uninstall `packages`, by ID.
    Uninstalling { packages: Vec<String> },
}
