//! Why a `Dotfiles.Termux/Deb` operation failed, as data: the binary words
//! it for dsc.

use std::path::PathBuf;

/// Why an operation failed.
#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    /// An effect failed, carrying what the binary made of it.
    Effect(String),
    /// The `.deb` at `path` must be installed and `path` is relative.
    RelativePath { path: PathBuf },
    /// Installing the `.deb` at `path` left `package` at `installed`
    /// rather than `wanted`; `None` where it left none.
    WrongVersion {
        path: PathBuf,
        package: String,
        installed: Option<String>,
        wanted: String,
    },
}
