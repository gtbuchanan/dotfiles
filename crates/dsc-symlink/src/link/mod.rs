//! Symbolic links on disk.

use super::Found;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

/// What sits at `path` now, without following a link there.
///
/// # Errors
///
/// When `path` can't be inspected.
pub fn find(path: &Path) -> Result<Found, String> {
    match fs::symlink_metadata(path) {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Found::Missing),
        Err(error) => Err(format!("couldn't inspect {}: {error}", path.display())),
        Ok(metadata) if metadata.file_type().is_symlink() => fs::read_link(path)
            .map(Found::Symlink)
            .map_err(|error| format!("couldn't read {}: {error}", path.display())),
        Ok(_) => Ok(Found::Other),
    }
}

/// Makes `path` a link to `target`, creating its directory and replacing a
/// link or file already there. A directory there is left alone.
///
/// # Errors
///
/// When the directory can't be created, a directory is in the way, or the
/// link can't be written.
pub fn create(path: &Path, target: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("couldn't create {}: {error}", parent.display()))?;
    }
    if fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_dir()) {
        return Err(format!("won't replace the directory {}", path.display()));
    }
    #[cfg(unix)]
    let link = os::Link::to(target);
    #[cfg(windows)]
    let link = os::Link::to(target, path)
        .map_err(|error| format!("couldn't link {}: {error}", path.display()))?;
    /* Written beside the path and renamed over it, so the path never goes
    missing in between. */
    let mut staged = path.as_os_str().to_owned();
    staged.push(".dsc-symlink");
    let staged = Path::new(&staged);
    if let Ok(Found::Symlink(_)) = find(staged) {
        let _ = os::unlink(staged);
    }
    link.create(staged)
        .map_err(|error| format!("couldn't create {}: {error}", staged.display()))?;
    fs::rename(staged, path).map_err(|error| {
        let _ = os::unlink(staged);
        format!("couldn't replace {}: {error}", path.display())
    })
}

/// Removes the link at `path`, leaving anything that isn't a link.
///
/// # Errors
///
/// When the link can't be removed.
pub fn remove(path: &Path) -> Result<(), String> {
    match find(path)? {
        Found::Symlink(_) => {
            os::unlink(path).map_err(|error| format!("couldn't remove {}: {error}", path.display()))
        }
        Found::Missing | Found::Other => Ok(()),
    }
}

#[cfg(unix)]
mod unix;
#[cfg(unix)]
use unix as os;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows as os;

#[cfg(test)]
mod tests;
