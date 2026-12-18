//! Symbolic links through the Windows calls, which fix a link's kind.

use std::fs;
use std::io;
use std::os::windows::fs::{MetadataExt, symlink_dir, symlink_file};
use std::path::Path;

const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x10;

/// A link about to be written, to `target`, of the kind its target is.
pub struct Link<'a> {
    target: &'a Path,
    directory: bool,
}

impl<'a> Link<'a> {
    /// Prepares a link to `target`, to be placed at `path`, taking its
    /// kind from the target.
    ///
    /// Windows fixes whether a link is a file or directory link when it
    /// creates one, and a directory can't be opened through a file link.
    /// The target resolves as the link will resolve it: against `path`'s
    /// directory.
    ///
    /// # Errors
    ///
    /// When the target can't be read, which leaves no kind to follow.
    pub fn to(target: &'a Path, path: &Path) -> io::Result<Self> {
        let resolved = path
            .parent()
            .map_or_else(|| target.to_path_buf(), |directory| directory.join(target));
        let metadata = fs::metadata(&resolved).map_err(|error| {
            io::Error::new(
                error.kind(),
                format!(
                    "can't tell a file link from a directory link, as {} can't be read: {error}",
                    resolved.display()
                ),
            )
        })?;
        Ok(Link {
            target,
            directory: metadata.is_dir(),
        })
    }

    /// Writes the link at `path`.
    pub fn create(&self, path: &Path) -> io::Result<()> {
        if self.directory {
            symlink_dir(self.target, path)
        } else {
            symlink_file(self.target, path)
        }
    }
}

/// Removes the link at `path`.
///
/// A directory link comes out with `remove_dir`, which leaves its target
/// alone; `remove_file` refuses one.
pub fn unlink(path: &Path) -> io::Result<()> {
    if fs::symlink_metadata(path)?.file_attributes() & FILE_ATTRIBUTE_DIRECTORY == 0 {
        fs::remove_file(path)
    } else {
        fs::remove_dir(path)
    }
}
