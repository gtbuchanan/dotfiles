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
    ParentUncreatable { path: PathBuf, source: io::Error },
    /// The link at `path` couldn't be removed.
    Undeletable { path: PathBuf, source: io::Error },
    /// COM couldn't be initialized on this thread.
    #[cfg(windows)]
    ComUnavailable { source: windows::core::Error },
    /// The shell couldn't create a link.
    #[cfg(windows)]
    ShellLinkUncreatable { source: windows::core::Error },
    /// The shell couldn't load the file at `path` as a link.
    #[cfg(windows)]
    LinkUnloadable {
        path: PathBuf,
        source: windows::core::Error,
    },
    /// The shell couldn't read the target of the link at `path`.
    #[cfg(windows)]
    TargetUnreadable {
        path: PathBuf,
        source: windows::core::Error,
    },
    /// The shell refused the link's target.
    #[cfg(windows)]
    TargetRefused { source: windows::core::Error },
    /// The shell couldn't save the link at `path`.
    #[cfg(windows)]
    LinkUnsavable {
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
