//! Why a `Dotfiles/Symlink` or `Dotfiles/SymlinkList` operation failed, as
//! data, with each message wording only its own part and leaving its cause
//! to its source.

use std::io;
use std::path::PathBuf;

/// Why an operation failed.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// What sits at `path` couldn't be inspected.
    #[error("couldn't inspect {}", path.display())]
    Uninspectable { path: PathBuf, source: io::Error },
    /// The link or directory at `path` couldn't be read.
    #[error("couldn't read {}", path.display())]
    Unreadable { path: PathBuf, source: io::Error },
    /// The directory `path`, which a link goes in, couldn't be created.
    #[error("couldn't create {}", path.display())]
    ParentUncreatable { path: PathBuf, source: io::Error },
    /// A directory holds `path`, which the resource never replaces.
    #[error("won't replace the directory {}", path.display())]
    DirectoryInTheWay { path: PathBuf },
    /// Windows can't link `path` to `target`, which it can't read to tell a
    /// file link from a directory link.
    #[error(
        "couldn't link {}: can't tell a file link from a directory link, as {} can't be read",
        path.display(),
        target.display()
    )]
    LinkKindUnknown {
        path: PathBuf,
        target: PathBuf,
        source: io::Error,
    },
    /// The link staged at `path` couldn't be written.
    #[error("couldn't create {}", path.display())]
    StagedLinkUnwritable { path: PathBuf, source: io::Error },
    /// The staged link couldn't be renamed over `path`.
    #[error("couldn't replace {}", path.display())]
    StagedLinkUnrenamable { path: PathBuf, source: io::Error },
    /// The link at `path` couldn't be removed.
    #[error("couldn't remove {}", path.display())]
    Undeletable { path: PathBuf, source: io::Error },
}

#[cfg(test)]
mod tests {
    use super::Error;
    use std::io;
    use std::path::PathBuf;

    fn denied() -> io::Error {
        io::Error::other("access denied")
    }

    #[test]
    fn words_an_uninspectable_path() {
        let error = Error::Uninspectable {
            path: PathBuf::from("agent"),
            source: denied(),
        };
        assert_eq!(error.to_string(), "couldn't inspect agent");
    }

    #[test]
    fn words_an_unreadable_link() {
        let error = Error::Unreadable {
            path: PathBuf::from("agent"),
            source: denied(),
        };
        assert_eq!(error.to_string(), "couldn't read agent");
    }

    #[test]
    fn words_an_uncreatable_directory() {
        let error = Error::ParentUncreatable {
            path: PathBuf::from("links"),
            source: denied(),
        };
        assert_eq!(error.to_string(), "couldn't create links");
    }

    #[test]
    fn words_a_directory_in_the_way() {
        let error = Error::DirectoryInTheWay {
            path: PathBuf::from("agent"),
        };
        assert_eq!(error.to_string(), "won't replace the directory agent");
    }

    #[test]
    fn words_a_link_of_unknown_kind() {
        let error = Error::LinkKindUnknown {
            path: PathBuf::from("agent"),
            target: PathBuf::from("missing"),
            source: denied(),
        };
        assert_eq!(
            error.to_string(),
            "couldn't link agent: can't tell a file link from a directory link, as missing can't be read"
        );
    }

    #[test]
    fn words_an_unstaged_link() {
        let error = Error::StagedLinkUnwritable {
            path: PathBuf::from("agent.dsc-symlink"),
            source: denied(),
        };
        assert_eq!(error.to_string(), "couldn't create agent.dsc-symlink");
    }

    #[test]
    fn words_an_irreplaceable_path() {
        let error = Error::StagedLinkUnrenamable {
            path: PathBuf::from("agent"),
            source: denied(),
        };
        assert_eq!(error.to_string(), "couldn't replace agent");
    }

    #[test]
    fn words_an_undeletable_link() {
        let error = Error::Undeletable {
            path: PathBuf::from("agent"),
            source: denied(),
        };
        assert_eq!(error.to_string(), "couldn't remove agent");
    }
}
