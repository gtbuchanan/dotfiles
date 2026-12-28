//! Why a `Dotfiles/FilePurge` operation failed, as data, with each message
//! wording only its own part and leaving its cause to its source.

use std::io;
use std::path::PathBuf;

/// Why an operation failed, carrying the file system's own error.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The directory exists but couldn't be read.
    #[error("couldn't read {}", directory.display())]
    DirectoryUnreadable {
        directory: PathBuf,
        source: io::Error,
    },
    /// The file at `path` couldn't be deleted, for a reason other than a
    /// refused permission.
    #[error("couldn't delete {}", path.display())]
    Undeletable { path: PathBuf, source: io::Error },
}

#[cfg(test)]
mod tests {
    use super::Error;
    use std::io;
    use std::path::PathBuf;

    #[test]
    fn words_an_unreadable_directory() {
        let error = Error::DirectoryUnreadable {
            directory: PathBuf::from("desktop"),
            source: io::Error::other("disk gone"),
        };
        assert_eq!(error.to_string(), "couldn't read desktop");
    }

    #[test]
    fn words_a_file_it_couldnt_delete() {
        let error = Error::Undeletable {
            path: PathBuf::from("a.lnk"),
            source: io::Error::other("disk gone"),
        };
        assert_eq!(error.to_string(), "couldn't delete a.lnk");
    }
}
