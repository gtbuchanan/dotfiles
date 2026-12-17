//! Symbolic links on disk.

use super::Found;
use std::fs;
use std::io::ErrorKind;
use std::os::unix::fs::symlink;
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
    /* Written beside the path and renamed over it, so the path never goes
    missing in between. */
    let mut staged = path.as_os_str().to_owned();
    staged.push(".dsc-symlink");
    let staged = Path::new(&staged);
    let _ = fs::remove_file(staged);
    symlink(target, staged)
        .map_err(|error| format!("couldn't create {}: {error}", staged.display()))?;
    fs::rename(staged, path).map_err(|error| {
        let _ = fs::remove_file(staged);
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
        Found::Symlink(_) => fs::remove_file(path)
            .map_err(|error| format!("couldn't remove {}: {error}", path.display())),
        Found::Missing | Found::Other => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::{create, find, remove};
    use crate::Found;
    use std::fs;
    use std::path::Path;
    use tempfile::TempDir;

    fn sandbox() -> TempDir {
        tempfile::tempdir().expect("a temporary directory")
    }

    #[test]
    fn finds_nothing_at_a_missing_path() {
        let dir = sandbox();
        assert_eq!(find(&dir.path().join("link")), Ok(Found::Missing));
    }

    #[test]
    fn finds_a_link_s_stored_target() {
        let dir = sandbox();
        let link = dir.path().join("link");
        std::os::unix::fs::symlink("../missing/target", &link).expect("a link");
        assert_eq!(find(&link), Ok(Found::Symlink("../missing/target".into())));
    }

    #[test]
    fn finds_a_file_that_is_no_link() {
        let dir = sandbox();
        let file = dir.path().join("file");
        fs::write(&file, "").expect("a file");
        assert_eq!(find(&file), Ok(Found::Other));
    }

    #[test]
    fn creates_the_link_and_its_directory() {
        let dir = sandbox();
        let link = dir.path().join("etc/ssh/start_agent.sh");
        create(&link, Path::new("/target")).expect("created");
        assert_eq!(fs::read_link(&link).ok(), Some("/target".into()));
    }

    #[test]
    fn replaces_a_link_to_another_target() {
        let dir = sandbox();
        let link = dir.path().join("link");
        std::os::unix::fs::symlink("/old", &link).expect("a link");
        create(&link, Path::new("/new")).expect("replaced");
        assert_eq!(fs::read_link(&link).ok(), Some("/new".into()));
    }

    #[test]
    fn replaces_a_file_in_the_way() {
        let dir = sandbox();
        let link = dir.path().join("link");
        fs::write(&link, "stale").expect("a file");
        create(&link, Path::new("/new")).expect("replaced");
        assert_eq!(fs::read_link(&link).ok(), Some("/new".into()));
    }

    #[test]
    fn refuses_to_replace_a_directory() {
        let dir = sandbox();
        let link = dir.path().join("link");
        fs::create_dir(&link).expect("a directory");
        assert!(create(&link, Path::new("/new")).is_err());
    }

    #[test]
    fn keeps_a_directory_it_refuses_to_replace() {
        let dir = sandbox();
        let link = dir.path().join("link");
        fs::create_dir(&link).expect("a directory");
        let _ = create(&link, Path::new("/new"));
        assert!(link.is_dir());
    }

    #[test]
    fn removes_a_link() {
        let dir = sandbox();
        let link = dir.path().join("link");
        std::os::unix::fs::symlink("/target", &link).expect("a link");
        remove(&link).expect("removed");
        assert_eq!(find(&link), Ok(Found::Missing));
    }

    #[test]
    fn leaves_a_file_that_is_no_link() {
        let dir = sandbox();
        let file = dir.path().join("file");
        fs::write(&file, "kept").expect("a file");
        let _ = remove(&file);
        assert_eq!(fs::read_to_string(&file).ok(), Some("kept".into()));
    }
}
