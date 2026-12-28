//! Why a `Dotfiles/WinGetPackage` operation failed, as data: the binary
//! words it for dsc.

use crate::Unsettled;
use std::io;
use std::path::PathBuf;

/// Why an operation failed.
#[derive(Debug)]
pub enum Error {
    /// winget couldn't be run.
    WingetUnrunnable { source: io::Error },
    /// winget run with `args` failed, after printing `printed` to its
    /// stdout.
    WingetFailed { args: Vec<String>, printed: String },
    /// The document `winget import` reads couldn't be written to `path`.
    ImportUnwritable { path: PathBuf, source: io::Error },
    /// `winget list` exited with `code`, neither of the two it answers
    /// with, after printing `printed`.
    ListFailed { code: u32, printed: String },
    /// `winget list` exited without a code, after printing `printed`.
    ListKilled { printed: String },
    /// `winget source export` describes no source named `name`.
    NoSource { name: String },
    /// `set` left these packages as it found them.
    Unsettled(Unsettled),
}
