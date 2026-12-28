//! Why a `Dotfiles.Termux/Deb` operation failed, as data: the binary words
//! it for dsc.

use std::ffi::OsString;
use std::io;
use std::path::PathBuf;

/// Why an operation failed.
#[derive(Debug)]
pub enum Error {
    /// `tool` couldn't be run.
    ToolUnrunnable {
        tool: &'static str,
        source: io::Error,
    },
    /// apt-get run with `args` failed, after printing `printed` to its
    /// stderr.
    AptGetFailed {
        args: Vec<OsString>,
        printed: String,
    },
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
