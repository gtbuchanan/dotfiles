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
/// A file a running program holds is moved aside to `<path>.dsc-symlink-old`
/// and removed by the first run after the program stops.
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
    /* An earlier run's, which a program still running from it kept from
    being removed then. */
    let _ = fs::remove_file(beside(path, SET_ASIDE));
    /* Written beside the path and renamed over it, so the path never goes
    missing in between. */
    let staged = beside(path, ".dsc-symlink");
    let staged = staged.as_path();
    if let Ok(Found::Symlink(_)) = find(staged) {
        let _ = os::unlink(staged);
    }
    link.create(staged)
        .map_err(|error| format!("couldn't create {}: {error}", staged.display()))?;
    fs::rename(staged, path)
        .or_else(|error| replace_held_file(staged, path, error))
        .map_err(|error| {
            let _ = os::unlink(staged);
            format!("couldn't replace {}: {error}", path.display())
        })
}

/// Renames `staged` over `path` once the file there, which refused to be
/// replaced, has been moved aside.
///
/// Windows won't delete a file a running program was loaded from, and a
/// rename over it deletes it, but it will rename the file itself.
fn replace_held_file(staged: &Path, path: &Path, error: std::io::Error) -> std::io::Result<()> {
    let aside = beside(path, SET_ASIDE);
    /* A file held some other way refuses the move too, and the replace's
    error says more than the move's would. */
    fs::rename(path, &aside).map_err(|_| error)?;
    /* Puts the held file back rather than leave the path empty. */
    fs::rename(staged, path).inspect_err(|_| drop(fs::rename(&aside, path)))?;
    /* Fails while the program still runs; the next run retries. */
    let _ = fs::remove_file(&aside);
    Ok(())
}

/// The suffix of the name a held file is moved aside to.
const SET_ASIDE: &str = ".dsc-symlink-old";

/// `path` with `suffix` appended to its file name.
fn beside(path: &Path, suffix: &str) -> std::path::PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    name.into()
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
