//! Why a `Dotfiles/VSCodeExtension` operation failed, as data: the binary
//! words it for dsc.

use crate::Unsettled;

/// Why an operation failed.
#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    /// An effect failed, carrying what the binary made of it.
    Effect(String),
    /// The instance asks for extensions and VS Code isn't on PATH.
    NoCode,
    /// `set` left these extensions as it found them.
    Unsettled(Unsettled),
}
