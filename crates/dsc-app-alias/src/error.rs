//! Why a `Dotfiles.Windows/AppExecutionAlias` operation failed, which the
//! binary words for dsc.

use std::io;
use std::path::PathBuf;

/// Why an operation failed.
#[derive(Debug)]
pub enum Error {
    /// `LOCALAPPDATA` isn't set, so no alias has a path.
    NoLocalAppData,
    /// The instance's name is anything but one file name.
    NotAFileName { name: String },
    /// Off Windows, where no path holds an alias.
    OffWindows { path: PathBuf },
    /// What's at `path` couldn't be read.
    Unreadable { path: PathBuf, source: io::Error },
    /// The alias at `path` couldn't be removed.
    Undeletable { path: PathBuf, source: io::Error },
    /// The instance wants an alias that isn't there, which only the app that
    /// owns it can install.
    AliasUncreatable,
}
