//! What the `Dotfiles/SymlinkList` resource needs from outside the process,
//! beyond the links `Dotfiles/Symlink` reaches. The binary implements it with
//! the file system and dsc's warnings; tests replace it.

use crate::symlink::Error;
use crate::symlink_list::Warning;
use std::path::Path;

/// What the resource needs from outside the process: the links themselves,
/// and the directories around them.
pub trait Effects: crate::symlink::effects::Effects {
    /// The names of the entries of `dir`, or none when it doesn't exist.
    ///
    /// # Errors
    ///
    /// When `dir` exists but can't be read.
    fn entries(&self, dir: &Path) -> Result<Vec<String>, Error>;

    /// Whether `path` is a directory, following a link there.
    fn is_dir(&self, path: &Path) -> bool;

    /// Whether `path` is a file, following a link there.
    fn is_file(&self, path: &Path) -> bool;

    /// Reports `warning` to dsc.
    fn warn(&self, warning: &Warning);
}
