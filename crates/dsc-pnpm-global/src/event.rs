//! What the `Dotfiles/PnpmGlobal` resource reports while it runs, as data:
//! the binary renders it as text for dsc.

/// One step of a run worth reporting.
#[derive(Debug, PartialEq, Eq)]
pub enum Event {
    /// pnpm is about to install `packages`, each as `name@version`, which
    /// can take minutes.
    Installing { packages: Vec<String> },
}
