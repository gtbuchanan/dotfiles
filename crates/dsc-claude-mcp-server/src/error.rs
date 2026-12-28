//! Why a `Dotfiles/ClaudeMcpServer` operation failed, which the binary words
//! for dsc.

use std::io;
use std::path::PathBuf;

/// Why an operation failed.
#[derive(Debug)]
pub enum Error {
    /// The home directory, which holds Claude's config by default, couldn't
    /// be found.
    NoHome,
    /// Claude's config at `path` couldn't be read.
    ConfigUnreadable { path: PathBuf, source: io::Error },
    /// Claude's config isn't JSON.
    ConfigUnparsable { source: serde_json::Error },
    /// No `claude` was found on PATH.
    ClaudeMissing { source: which::Error },
    /// `claude` couldn't be run.
    ClaudeUnrunnable { source: io::Error },
    /// `claude` run with `args` failed, after printing `printed` to its
    /// stderr.
    ClaudeFailed { args: Vec<String>, printed: String },
    /// An instance keeps a server registered without defining it.
    NoDefinition,
    /// Claude doesn't hold server `name` as declared after `set` registered
    /// it.
    NotHeldAsDeclared { name: String },
}
