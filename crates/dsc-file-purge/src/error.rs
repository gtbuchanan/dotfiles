//! Why a `Dotfiles/FilePurge` operation failed, as data: the binary words
//! it for dsc.

use std::io;
use std::path::PathBuf;

/// Why an operation failed, carrying the file system's own error.
#[derive(Debug)]
pub enum Error {
    /// The directory exists but couldn't be read.
    DirectoryUnreadable {
        directory: PathBuf,
        source: io::Error,
    },
    /// The file at `path` couldn't be deleted, for a reason other than a
    /// refused permission.
    Undeletable { path: PathBuf, source: io::Error },
}
