//! What the `Dotfiles/FilePurge` resource needs from outside the process.
//! The binary implements it with the file system and dsc's trace lines;
//! tests replace it.

use crate::file_purge::error::Error;
use crate::file_purge::event::Event;
use std::io;
use std::path::Path;

/// What the resource needs from outside the process.
pub trait Effects {
    /// The names of the files directly in `directory` whose extension is
    /// `extension`, as `crate::file_purge::matching` reads them.
    ///
    /// # Errors
    ///
    /// When the directory exists but can't be read.
    fn matching(&self, directory: &Path, extension: &str) -> Result<Vec<String>, Error>;

    /// Deletes the file at `path`.
    ///
    /// # Errors
    ///
    /// As the file system reports, so a refusal can be told from a failure.
    fn remove(&self, path: &Path) -> io::Result<()>;

    /// Tells whoever runs the resource that `event` happened.
    fn report(&self, event: Event);
}
