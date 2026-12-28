//! Why a `Dotfiles.Windows/VSComponents` operation failed, as data: the
//! binary words it for dsc.

use crate::Unsettled;
use std::io;

/// Why an operation failed.
#[derive(Debug)]
pub enum Error {
    /// `ProgramFiles(x86)`, which holds the installer's directory, isn't
    /// set.
    ProgramFilesX86Unset,
    /// The installer's `tool`, vswhere or setup, couldn't be run.
    ToolUnrunnable {
        tool: &'static str,
        source: io::Error,
    },
    /// vswhere failed, after printing `printed` to its stderr.
    VswhereFailed { printed: String },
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
