//! What the `Dotfiles/Symlink` resource needs from outside the process. The
//! binary implements it with `dotfiles_symlink`; tests replace it.

use crate::symlink::Error;
use crate::symlink::Found;
use std::path::Path;

/// What the resource needs from outside the process.
pub trait Effects {
    /// What sits at `path` now, without following a link there.
    ///
    /// # Errors
    ///
    /// When `path` can't be inspected.
    fn find(&self, path: &Path) -> Result<Found, Error>;

    /// Makes `path` a link to `target`, replacing a link or file there.
    ///
    /// # Errors
    ///
    /// When a directory is in the way, or the link can't be written.
    fn create(&self, path: &Path, target: &Path) -> Result<(), Error>;

    /// Removes the link at `path`, leaving anything that isn't a link.
    ///
    /// # Errors
    ///
    /// When the link can't be removed.
    fn remove(&self, path: &Path) -> Result<(), Error>;
}
