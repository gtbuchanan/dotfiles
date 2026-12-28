//! What the `Dotfiles.Windows/AppExecutionAlias` resource needs from outside
//! the process. The binary implements it with the environment and the file
//! system; tests replace it.

use crate::Found;
use crate::error::Error;
use std::path::{Path, PathBuf};

/// What the resource needs from outside the process.
pub trait Effects {
    /// The Local `AppData` folder, or `None` where `LOCALAPPDATA` isn't set.
    fn local_app_data(&self) -> Option<PathBuf>;

    /// What's at `path`, read without following a reparse point there.
    ///
    /// # Errors
    ///
    /// When `path` can't be read for a reason other than its absence.
    fn find(&self, path: &Path) -> Result<Found, Error>;

    /// Removes the file at `path`; a reparse point goes, not what it points
    /// at.
    ///
    /// # Errors
    ///
    /// When it can't be removed.
    fn remove(&self, path: &Path) -> Result<(), Error>;
}
