//! Why a `Dotfiles.Windows/VSComponents` operation failed, as data: the
//! binary words it for dsc.

use crate::Unsettled;

/// Why an operation failed.
#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    /// An effect failed, carrying what the binary made of it.
    Effect(String),
    /// vswhere printed something other than its JSON; `error` says how.
    VswhereOutputUnreadable { error: String },
    /// More than one installation of `product` from `channel`, so nothing
    /// says which to change.
    Ambiguous { product: String, channel: String },
    /// The installation at `path` is incomplete, so its packages can't be
    /// trusted.
    Incomplete { path: String },
    /// The instance asks for components and no installation of `product`
    /// from `channel` exists.
    NotInstalled { product: String, channel: String },
    /// The installer exited with `code`, after printing `printed`.
    InstallerFailed { code: i32, printed: String },
    /// A signal ended the installer, after it printed `printed`.
    InstallerKilled { printed: String },
    /// `set` left these components as it found them.
    Unsettled(Unsettled),
}
