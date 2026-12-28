//! Why a `Dotfiles.Termux/Package` operation failed, as data: the binary
//! words it for dsc.

use std::io;

/// Why an operation failed.
#[derive(Debug)]
pub enum Error {
    /// `tool` couldn't be run.
    ToolUnrunnable {
        tool: &'static str,
        source: io::Error,
    },
    /// pkg run with `args` failed, after printing `printed` to its stderr.
    PkgFailed { args: Vec<String>, printed: String },
    /// `pkg install` left `packages` missing.
    StillMissing { packages: Vec<String> },
}
