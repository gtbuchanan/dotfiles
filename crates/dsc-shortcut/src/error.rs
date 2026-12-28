//! Why a `Dotfiles.Windows/Shortcut` operation failed, which the binary
//! words for dsc.

use std::io;
use std::path::PathBuf;

/// Why an operation failed.
#[derive(Debug)]
pub enum Error {
    /// Off Windows, where no shell link can be reached at `path`.
    OffWindows { path: PathBuf, access: Access },
    /// The directory `path`, which the link goes in, couldn't be created.
    DirectoryUncreatable { path: PathBuf, source: io::Error },
    /// The link at `path` couldn't be removed.
    Undeletable { path: PathBuf, source: io::Error },
    /// COM couldn't be initialized on this thread.
    #[cfg(windows)]
    NoCom { source: windows::core::Error },
    /// The shell couldn't create a link.
    #[cfg(windows)]
    NoShellLink { source: windows::core::Error },
    /// The shell couldn't load the file at `path` as a link.
    #[cfg(windows)]
    Unloadable {
        path: PathBuf,
        source: windows::core::Error,
    },
    /// The shell couldn't read the target of the link at `path`.
    #[cfg(windows)]
    Unreadable {
        path: PathBuf,
        source: windows::core::Error,
    },
    /// The shell refused the link's target.
    #[cfg(windows)]
    TargetRefused { source: windows::core::Error },
    /// The shell couldn't save the link at `path`.
    #[cfg(windows)]
    Unsaved {
        path: PathBuf,
        source: windows::core::Error,
    },
}

/// What an operation off Windows tried to do with a link.
#[derive(Debug, PartialEq, Eq)]
pub enum Access {
    Read,
    Write,
}
