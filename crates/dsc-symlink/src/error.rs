//! Why a `Dotfiles/Symlink` or `Dotfiles/SymlinkList` operation failed,
//! which the binaries word for dsc.

use std::io;
use std::path::PathBuf;

/// Why an operation failed.
#[derive(Debug)]
pub enum Error {
    /// What sits at `path` couldn't be inspected.
    Uninspectable { path: PathBuf, source: io::Error },
    /// The link or directory at `path` couldn't be read.
    Unreadable { path: PathBuf, source: io::Error },
    /// The directory `path`, which a link goes in, couldn't be created.
    ParentUncreatable { path: PathBuf, source: io::Error },
    /// A directory holds `path`, which the resource never replaces.
    DirectoryInTheWay { path: PathBuf },
    /// Windows can't link `path` to `target`, which it can't read to tell a
    /// file link from a directory link.
    LinkKindUnknown {
        path: PathBuf,
        target: PathBuf,
        source: io::Error,
    },
    /// The link staged at `path` couldn't be written.
    StagedLinkUnwritable { path: PathBuf, source: io::Error },
    /// The staged link couldn't be renamed over `path`.
    StagedLinkUnrenamable { path: PathBuf, source: io::Error },
    /// The link at `path` couldn't be removed.
    Undeletable { path: PathBuf, source: io::Error },
}
