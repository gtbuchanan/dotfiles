//! Symbolic links through the Unix calls.

use std::fs;
use std::io;
use std::path::Path;

/// A link about to be written, to `target`.
pub struct Link<'a> {
    target: &'a Path,
}

impl<'a> Link<'a> {
    /// Prepares a link to `target`, which Unix writes whatever the
    /// target is, or whether it exists.
    pub fn to(target: &'a Path) -> Self {
        Link { target }
    }

    /// Writes the link at `path`.
    pub fn create(&self, path: &Path) -> io::Result<()> {
        std::os::unix::fs::symlink(self.target, path)
    }
}

/// Removes the link at `path`.
pub fn unlink(path: &Path) -> io::Result<()> {
    fs::remove_file(path)
}
