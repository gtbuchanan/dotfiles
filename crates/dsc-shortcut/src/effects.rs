//! What the `Dotfiles.Windows/Shortcut` resource needs from outside the
//! process. The binary implements it with the shell's links and the file
//! system; tests replace it.

use crate::error::Error;
use std::path::Path;

/// What the resource needs from outside the process.
pub trait Effects {
    /// The target the link at `path` points to, or none when there's no
    /// file at `path`.
    ///
    /// # Errors
    ///
    /// When `path` exists and can't be read as a link.
    fn target(&self, path: &Path) -> Result<Option<String>, Error>;

    /// Writes a link at `path` to `target`, creating its directory and
    /// replacing any file there.
    ///
    /// # Errors
    ///
    /// When the directory or the link can't be written.
    fn write(&self, path: &Path, target: &str) -> Result<(), Error>;

    /// Removes the file at `path`.
    ///
    /// # Errors
    ///
    /// When it can't be removed.
    fn remove(&self, path: &Path) -> Result<(), Error>;
}
