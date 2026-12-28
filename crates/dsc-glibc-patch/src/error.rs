//! Why a `Dotfiles.Termux/GlibcPatch` operation failed, as data: the
//! binary words it for dsc.

use std::io;
use std::path::PathBuf;

/// Why an operation failed.
#[derive(Debug)]
pub enum Error {
    /// Neither `TERMUX__PREFIX` nor `PREFIX` names the Termux prefix.
    NoPrefix,
    /// grun couldn't be run.
    GrunUnrunnable { source: io::Error },
    /// `grun -c` failed, after printing `printed` to its stderr.
    GrunFailed { printed: String },
    /// glibc-runner ships no loader for the machine `arch` names.
    NoLoader { arch: String },
    /// The binary at `path` couldn't be opened; `error` says why.
    Unopenable { path: PathBuf, error: String },
    /// The binary at `path` couldn't be read as ELF.
    Unreadable { path: PathBuf, why: Unreadable },
    /// The binary at `path` is statically linked, with no interpreter to
    /// patch.
    StaticallyLinked { path: PathBuf },
    /// `grun -c` left the binary at `path` naming another interpreter.
    Unpatched { path: PathBuf },
}

/// Why a binary couldn't be read as ELF, carrying what the reader said.
#[derive(Debug, PartialEq, Eq)]
pub enum Unreadable {
    /// It isn't an ELF binary the reader can open.
    Elf(String),
    /// Its interpreter segment couldn't be read.
    Interpreter(String),
    /// Its interpreter isn't UTF-8.
    NotUtf8(String),
}
