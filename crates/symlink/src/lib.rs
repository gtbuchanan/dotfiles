//! Symbolic links on disk: what sits at a path, and a symlink written beside
//! its path and renamed over it, so the path never goes missing in between.

pub use error::Error;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// What sits at a symlink's path now.
#[derive(Debug, PartialEq, Eq)]
pub enum Found {
    /// Nothing.
    Missing,
    /// A symbolic link, holding this target as stored.
    Symlink(PathBuf),
    /// A file or directory that isn't a symbolic link.
    Other,
}

/// What sits at `path` now, without following a link there.
///
/// # Errors
///
/// When `path` can't be inspected.
pub fn find(path: &Path) -> Result<Found, Error> {
    match fs::symlink_metadata(path) {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Found::Missing),
        Err(source) => Err(Error::Uninspectable {
            path: path.to_owned(),
            source,
        }),
        Ok(metadata) if metadata.file_type().is_symlink() => fs::read_link(path)
            .map(Found::Symlink)
            .map_err(|source| Error::Unreadable {
                path: path.to_owned(),
                source,
            }),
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
pub fn create(path: &Path, target: &Path) -> Result<(), Error> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|source| Error::ParentUncreatable {
            path: parent.to_owned(),
            source,
        })?;
    }
    if fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_dir()) {
        return Err(Error::DirectoryInTheWay {
            path: path.to_owned(),
        });
    }
    #[cfg(unix)]
    let link = os::Link::to(target);
    #[cfg(windows)]
    let link = os::Link::to(target, path)?;
    /* Written beside the path and renamed over it, so the path never goes
    missing in between. */
    let mut staged = path.as_os_str().to_owned();
    staged.push(".staged-symlink");
    let staged = Path::new(&staged);
    if let Ok(Found::Symlink(_)) = find(staged) {
        let _ = os::unlink(staged);
    }
    link.create(staged)
        .map_err(|source| Error::StagedLinkUnwritable {
            path: staged.to_owned(),
            source,
        })?;
    fs::rename(staged, path).map_err(|source| {
        let _ = os::unlink(staged);
        Error::StagedLinkUnrenamable {
            path: path.to_owned(),
            source,
        }
    })
}

/// Removes the link at `path`, leaving anything that isn't a link.
///
/// # Errors
///
/// When the link can't be removed.
pub fn remove(path: &Path) -> Result<(), Error> {
    match find(path)? {
        Found::Symlink(_) => os::unlink(path).map_err(|source| Error::Undeletable {
            path: path.to_owned(),
            source,
        }),
        Found::Missing | Found::Other => Ok(()),
    }
}

mod error;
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
