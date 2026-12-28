//! Why a `Dotfiles/Font` operation failed, which the binary words for dsc.

use std::io;
use std::path::PathBuf;
use std::process::ExitStatus;

/// Why an operation failed.
#[derive(Debug)]
pub enum Error {
    /// The instance names a `termuxFont` off Termux.
    TermuxFontOffTermux,
    /// The instance's `termuxFont` is anything but a file name.
    NotAFileName { font: String },
    /// Two fonts in `dir` would register under `name`.
    Clash { dir: String, name: String },
    /// The font directory `path` couldn't be read.
    Unreadable { path: PathBuf, source: io::Error },
    /// The entry `path` in the font directory couldn't be inspected.
    Uninspectable { path: PathBuf, source: io::Error },
    /// `path` isn't valid Unicode, which a registration needs.
    NotUnicode { path: PathBuf },
    /// The font directory `dir` holds no `font`.
    NoFont { dir: PathBuf, font: String },
    /// Termux's font file couldn't be read or linked.
    Link(dotfiles_dsc_symlink::error::Error),
    /// The record of Termux's reload couldn't be written.
    Unrecorded { source: io::Error },
    /// `HOME` isn't set, so Termux's font file has no path.
    NoHome,
    /// Fonts are registered off Windows.
    OffWindows,
    /// The registry key `key` couldn't be opened.
    KeyUnopenable {
        key: &'static str,
        source: io::Error,
    },
    /// The registry value registering the font `name` couldn't be written.
    ValueUnwritable { name: String, source: io::Error },
    /// The registry value registering the font `name` couldn't be deleted.
    ValueUndeletable { name: String, source: io::Error },
    /// `termux-reload-settings` couldn't be run.
    ReloadUnrunnable { source: io::Error },
    /// `termux-reload-settings` ran and failed.
    ReloadFailed { status: ExitStatus },
}
