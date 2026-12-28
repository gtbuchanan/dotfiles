//! What the `Dotfiles/Font` resource needs from outside the process. The
//! binary implements it with the OS it was built for, the registry on
//! Windows and `termux-reload-settings` on Termux; tests replace it.

use crate::error::Error;
use crate::registry::Changes;
use std::path::{Path, PathBuf};

/// Which OS's font system the resource serves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    /// Windows, which loads fonts from the user's registrations.
    Windows,
    /// Termux, whose terminal takes one font file.
    Termux,
    /// Any other, whose font system finds the directory itself.
    Other,
}

/// What the resource needs from outside the process.
pub trait Effects {
    /// The OS this process serves.
    fn platform(&self) -> Platform;

    /// What brings the user's registrations of the fonts in `dir` up to
    /// date. Asked on Windows only.
    ///
    /// # Errors
    ///
    /// When the directory or the registry can't be read.
    fn changes(&self, dir: &Path) -> Result<Changes, Error>;

    /// Applies `changes` to the user's registrations and the session's
    /// loaded fonts. Asked on Windows only.
    ///
    /// # Errors
    ///
    /// When a registration can't be written or removed.
    fn register(&self, changes: &Changes) -> Result<(), Error>;

    /// Termux's font file, which links to the instance's font.
    ///
    /// # Errors
    ///
    /// When the home directory is unknown.
    fn font_file(&self) -> Result<PathBuf, Error>;

    /// Has Termux load its font again.
    ///
    /// # Errors
    ///
    /// When `termux-reload-settings` can't be run, or fails.
    fn reload(&self) -> Result<(), Error>;
}
