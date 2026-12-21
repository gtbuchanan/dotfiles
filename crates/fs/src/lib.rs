//! Filesystem conventions the binaries share.

use std::io::Write;
use std::path::Path;
use tempfile::NamedTempFile;

/// Writes `contents` to a temporary file beside `path`, then renames it into
/// place, so a reader sees either the previous file or this one, never half
/// of one. The temporary file is created under a random name and refuses one
/// that already exists, so a file or symlink planted ahead of time is never
/// written through. On unix it is readable by its owner alone. A failed write
/// removes it.
///
/// # Errors
///
/// When the temporary file can't be created, written, or renamed into place.
pub fn replace(path: &Path, contents: &[u8]) -> std::io::Result<()> {
    let mut temporary = NamedTempFile::new_in(path.parent().unwrap_or(Path::new(".")))?;
    temporary.write_all(contents)?;
    temporary.persist(path)?;
    Ok(())
}

/// Writes `contents` to `path` only when nothing is there yet, as `replace`
/// does but refusing to overwrite, so of two writers racing to create the
/// same file exactly one wins and the other learns it lost.
///
/// # Errors
///
/// `AlreadyExists` when `path` exists, and otherwise as `replace`.
pub fn create(path: &Path, contents: &[u8]) -> std::io::Result<()> {
    let mut temporary = NamedTempFile::new_in(path.parent().unwrap_or(Path::new(".")))?;
    temporary.write_all(contents)?;
    temporary.persist_noclobber(path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{create, replace};
    use dotfiles_test_utils::Sandbox;

    #[test]
    fn creates_a_file_that_did_not_exist() {
        let sandbox = Sandbox::new();
        create(&sandbox.root().join("new.json"), b"{}").unwrap();
        assert_eq!(sandbox.read("new.json").as_deref(), Some("{}"));
    }

    #[test]
    fn refuses_to_create_a_file_that_exists() {
        let sandbox = Sandbox::new();
        let path = sandbox.root().join("file.json");
        std::fs::write(&path, "old").unwrap();
        assert_eq!(
            create(&path, b"new").map_err(|error| error.kind()),
            Err(std::io::ErrorKind::AlreadyExists)
        );
    }

    #[test]
    fn leaves_a_file_it_refused_to_create_over() {
        let sandbox = Sandbox::new();
        let path = sandbox.root().join("file.json");
        std::fs::write(&path, "old").unwrap();
        let _ = create(&path, b"new");
        assert_eq!(sandbox.read("file.json").as_deref(), Some("old"));
    }

    #[test]
    fn writes_a_file_that_did_not_exist() {
        let sandbox = Sandbox::new();
        replace(&sandbox.root().join("new.json"), b"{}").unwrap();
        assert_eq!(sandbox.read("new.json").as_deref(), Some("{}"));
    }

    #[test]
    fn replaces_what_the_file_held() {
        let sandbox = Sandbox::new();
        let path = sandbox.root().join("file.json");
        std::fs::write(&path, "old").unwrap();
        replace(&path, b"new").unwrap();
        assert_eq!(sandbox.read("file.json").as_deref(), Some("new"));
    }

    #[test]
    fn leaves_nothing_beside_the_file() {
        let sandbox = Sandbox::new();
        replace(&sandbox.root().join("file.json"), b"{}").unwrap();
        let names: Vec<_> = std::fs::read_dir(sandbox.root())
            .unwrap()
            .flatten()
            .map(|entry| entry.file_name())
            .collect();
        assert_eq!(names, ["file.json"]);
    }

    #[test]
    fn leaves_nothing_behind_when_the_rename_fails() {
        let sandbox = Sandbox::new();
        let path = sandbox.root().join("occupied");
        std::fs::create_dir_all(path.join("inside")).unwrap();
        assert!(replace(&path, b"{}").is_err());
        let names: Vec<_> = std::fs::read_dir(sandbox.root())
            .unwrap()
            .flatten()
            .map(|entry| entry.file_name())
            .collect();
        assert_eq!(names, ["occupied"]);
    }

    #[test]
    fn fails_in_a_directory_that_does_not_exist() {
        let sandbox = Sandbox::new();
        assert!(replace(&sandbox.root().join("missing/file.json"), b"{}").is_err());
    }

    #[cfg(unix)]
    #[test]
    fn keeps_the_file_to_its_owner() {
        use std::os::unix::fs::PermissionsExt;
        let sandbox = Sandbox::new();
        let path = sandbox.root().join("file.json");
        replace(&path, b"{}").unwrap();
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[cfg(unix)]
    #[test]
    fn replaces_a_planted_symlink_rather_than_writing_through_it() {
        let sandbox = Sandbox::new();
        let target = sandbox.root().join("target");
        std::fs::write(&target, "untouched").unwrap();
        let path = sandbox.root().join("file.json");
        std::os::unix::fs::symlink(&target, &path).unwrap();
        replace(&path, b"{}").unwrap();
        assert_eq!(
            (
                sandbox.read("target").as_deref(),
                sandbox.read("file.json").as_deref()
            ),
            (Some("untouched"), Some("{}"))
        );
    }
}

// cargo-target-cache probe: cold run
// cargo-target-cache probe: warm run
// cargo-target-cache probe: cold run with the target-dir fix
// cargo-target-cache probe: warm run with the target-dir fix
