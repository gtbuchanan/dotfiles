//! Why a `Dotfiles/VSCodeExtension` operation failed, as data: the binary
//! words it for dsc.

use crate::Unsettled;
use std::io;

/// Why an operation failed.
#[derive(Debug)]
pub enum Error {
    /// `code` couldn't be run.
    CodeUnrunnable { source: io::Error },
    /// `code` run with `args` failed, after printing `printed`: its stderr,
    /// or its stdout where stderr is empty.
    CodeFailed { args: Vec<String>, printed: String },
    /// The instance asks for extensions and VS Code isn't on PATH.
    NoCode,
    /// `set` left these extensions as it found them.
    Unsettled(Unsettled),
}
