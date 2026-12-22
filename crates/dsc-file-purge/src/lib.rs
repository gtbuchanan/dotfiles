//! The decisions behind the `Dotfiles/FilePurge` DSC resource, which keeps
//! one directory free of files with one extension, such as the `.lnk`
//! shortcuts installers leave on the desktop.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;

/// The names of the files directly in `directory` whose extension is
/// `extension`, ignoring case, sorted. A missing directory holds none.
/// Subdirectories are left out, whatever their names.
///
/// # Errors
///
/// When the directory exists but can't be read.
pub fn matching(directory: &Path, extension: &str) -> Result<Vec<String>, String> {
    let entries = match fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(format!("couldn't read {}: {error}", directory.display())),
    };
    let unreadable = |error| format!("couldn't read {}: {error}", directory.display());
    let mut names = entries
        .map(|entry| {
            let entry = entry.map_err(unreadable)?;
            let is_file = entry.file_type().map_err(unreadable)?.is_file();
            let name = entry.file_name().to_string_lossy().into_owned();
            Ok((is_file && has_extension(&name, extension)).then_some(name))
        })
        .filter_map(Result::transpose)
        .collect::<Result<Vec<_>, String>>()?;
    names.sort();
    Ok(names)
}

fn has_extension(name: &str, extension: &str) -> bool {
    Path::new(name)
        .extension()
        .is_some_and(|actual| actual.eq_ignore_ascii_case(extension))
}

/// Deletes the files `matching` finds, and returns the names of those the
/// system refused to let it delete, which it skips.
///
/// # Errors
///
/// When the directory can't be read or a file can't be deleted for a reason
/// other than permission; the files before it stay deleted.
pub fn purge(directory: &Path, extension: &str) -> Result<Vec<String>, String> {
    purge_with(directory, extension, |path| fs::remove_file(path))
}

/// `purge`, deleting each file through `remove`.
///
/// # Errors
///
/// As `purge`.
pub fn purge_with(
    directory: &Path,
    extension: &str,
    mut remove: impl FnMut(&Path) -> io::Result<()>,
) -> Result<Vec<String>, String> {
    matching(directory, extension)?
        .into_iter()
        .filter_map(|name| {
            let path = directory.join(&name);
            match remove(&path) {
                Ok(()) => None,
                Err(error) if error.kind() == ErrorKind::PermissionDenied => Some(Ok(name)),
                Err(error) => Some(Err(format!("couldn't delete {}: {error}", path.display()))),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{matching, purge, purge_with};
    use std::fs;
    use std::io::{self, ErrorKind};
    use std::path::Path;
    use tempfile::TempDir;

    /// A directory holding `files`, and a subdirectory for each of `dirs`.
    fn directory(files: &[&str], dirs: &[&str]) -> TempDir {
        let dir = TempDir::new().expect("temp dir");
        for file in files {
            fs::write(dir.path().join(file), "").expect("write file");
        }
        for sub in dirs {
            fs::create_dir(dir.path().join(sub)).expect("create dir");
        }
        dir
    }

    #[test]
    fn lists_files_with_the_extension_sorted() {
        let dir = directory(&["b.lnk", "a.lnk", "desktop.ini"], &[]);
        assert_eq!(matching(dir.path(), "lnk").unwrap(), vec!["a.lnk", "b.lnk"]);
    }

    #[test]
    fn ignores_case_in_the_extension() {
        let dir = directory(&["Edge.LNK"], &[]);
        assert_eq!(matching(dir.path(), "lnk").unwrap(), vec!["Edge.LNK"]);
    }

    #[test]
    fn skips_a_subdirectory_named_with_the_extension() {
        let dir = directory(&[], &["folder.lnk"]);
        assert_eq!(matching(dir.path(), "lnk").unwrap(), Vec::<String>::new());
    }

    #[test]
    fn skips_a_file_whose_name_only_ends_in_the_extension() {
        let dir = directory(&["notlnk", "a.xlnk"], &[]);
        assert_eq!(matching(dir.path(), "lnk").unwrap(), Vec::<String>::new());
    }

    #[test]
    fn finds_nothing_in_a_missing_directory() {
        let dir = TempDir::new().expect("temp dir");
        assert_eq!(
            matching(&dir.path().join("missing"), "lnk").unwrap(),
            Vec::<String>::new()
        );
    }

    #[test]
    fn purge_deletes_the_matching_files() {
        let dir = directory(&["a.lnk", "b.LNK"], &[]);
        purge(dir.path(), "lnk").unwrap();
        assert!(!dir.path().join("a.lnk").exists() && !dir.path().join("b.LNK").exists());
    }

    #[test]
    fn purge_keeps_other_files() {
        let dir = directory(&["a.lnk", "desktop.ini"], &["folder.lnk"]);
        purge(dir.path(), "lnk").unwrap();
        let mut kept: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        kept.sort();
        assert_eq!(kept, vec!["desktop.ini", "folder.lnk"]);
    }

    #[test]
    fn purge_reports_a_file_it_may_not_delete() {
        let dir = directory(&["a.lnk"], &[]);
        assert_eq!(
            purge_with(
                dir.path(),
                "lnk",
                refusing("a.lnk", ErrorKind::PermissionDenied)
            )
            .unwrap(),
            vec!["a.lnk"]
        );
    }

    #[test]
    fn purge_deletes_the_files_after_one_it_may_not_delete() {
        let dir = directory(&["a.lnk", "b.lnk"], &[]);
        purge_with(
            dir.path(),
            "lnk",
            refusing("a.lnk", ErrorKind::PermissionDenied),
        )
        .unwrap();
        assert!(!dir.path().join("b.lnk").exists());
    }

    #[test]
    fn purge_fails_on_an_error_other_than_permission() {
        let dir = directory(&["a.lnk"], &[]);
        assert!(purge_with(dir.path(), "lnk", refusing("a.lnk", ErrorKind::Other)).is_err());
    }

    /// A delete function that fails on the file `name` with `kind`, and
    /// deletes any other file. Permissions can't refuse a deletion reliably
    /// here: a Windows token with backup and restore privileges enabled, as
    /// an elevated SSH session's is, deletes through any ACL.
    fn refusing(name: &'static str, kind: ErrorKind) -> impl FnMut(&Path) -> io::Result<()> {
        move |path| {
            if path.file_name().is_some_and(|file| file == name) {
                Err(io::Error::from(kind))
            } else {
                fs::remove_file(path)
            }
        }
    }
}
