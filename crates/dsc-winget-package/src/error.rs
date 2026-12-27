//! Why a `Dotfiles/WinGetPackage` operation failed, as data: the binary
//! words it for dsc.

use crate::Unsettled;

/// Why an operation failed.
#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    /// An effect failed, carrying what the binary made of it.
    Effect(String),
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
