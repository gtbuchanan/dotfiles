//! The decisions behind the `Dotfiles/FilePurge` DSC resource, which keeps
//! one directory free of files with one extension, such as the `.lnk`
//! shortcuts installers leave on the desktop. Deleting the files and
//! reporting those it may not reaches it through `effects::Effects`.

pub mod effects;
pub mod error;
mod instance;
mod plan;
pub mod resource;

use crate::file_purge::error::Error;
use std::fmt;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// What the resource tells dsc about without failing.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Warning {
    /// The system refused to let `set` delete the file at `path`, which
    /// stays.
    Refused { path: PathBuf },
}

impl fmt::Display for Warning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Warning::Refused { path } => write!(f, "not allowed to delete {}", path.display()),
        }
    }
}

/// The names of the files directly in `directory` whose extension is
/// `extension`, ignoring case, sorted. A missing directory holds none.
/// Subdirectories are left out, whatever their names.
///
/// # Errors
///
/// When the directory exists but can't be read.
pub fn matching(directory: &Path, extension: &str) -> Result<Vec<String>, Error> {
    let unreadable = |source| Error::DirectoryUnreadable {
        directory: directory.to_owned(),
        source,
    };
    let entries = match fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(unreadable(error)),
    };
    let mut names = entries
        .map(|entry| {
            let entry = entry.map_err(unreadable)?;
            let is_file = entry.file_type().map_err(unreadable)?.is_file();
            let name = entry.file_name().to_string_lossy().into_owned();
            Ok((is_file && has_extension(&name, extension)).then_some(name))
        })
        .filter_map(Result::transpose)
        .collect::<Result<Vec<_>, Error>>()?;
    names.sort();
    Ok(names)
}

fn has_extension(name: &str, extension: &str) -> bool {
    Path::new(name)
        .extension()
        .is_some_and(|actual| actual.eq_ignore_ascii_case(extension))
}

#[cfg(test)]
mod tests {
    use super::{Warning, matching};
    use std::fs;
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
    fn words_a_refused_deletion() {
        let warning = Warning::Refused {
            path: "desktop/a.lnk".into(),
        };
        assert_eq!(warning.to_string(), "not allowed to delete desktop/a.lnk");
    }
}
