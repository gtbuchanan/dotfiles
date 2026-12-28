//! Why a `Dotfiles.Windows/Shortcut` operation failed, as data, with each
//! message wording only its own part and leaving its cause to its source.

use std::io;
use std::path::PathBuf;

/// Why an operation failed.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// Off Windows, where no shell link can be reached at `path`.
    #[error(
        "can't {} {}: dsc-shortcut manages Windows shortcuts only",
        verb(access),
        path.display()
    )]
    OffWindows { path: PathBuf, access: Access },
    /// The directory `path`, which the link goes in, couldn't be created.
    #[error("couldn't create {}", path.display())]
    ParentUncreatable { path: PathBuf, source: io::Error },
    /// The link at `path` couldn't be removed.
    #[error("couldn't remove {}", path.display())]
    Undeletable { path: PathBuf, source: io::Error },
    /// COM couldn't be initialized on this thread.
    #[cfg(windows)]
    #[error("couldn't initialize COM")]
    ComUnavailable { source: windows::core::Error },
    /// The shell couldn't create a link.
    #[cfg(windows)]
    #[error("couldn't create a shell link")]
    ShellLinkUncreatable { source: windows::core::Error },
    /// The shell couldn't load the file at `path` as a link.
    #[cfg(windows)]
    #[error("couldn't load {}", path.display())]
    LinkUnloadable {
        path: PathBuf,
        source: windows::core::Error,
    },
    /// The shell couldn't read the target of the link at `path`.
    #[cfg(windows)]
    #[error("couldn't read {}", path.display())]
    TargetUnreadable {
        path: PathBuf,
        source: windows::core::Error,
    },
    /// The shell refused the link's target.
    #[cfg(windows)]
    #[error("couldn't set the link's target")]
    TargetRefused { source: windows::core::Error },
    /// The shell couldn't save the link at `path`.
    #[cfg(windows)]
    #[error("couldn't save {}", path.display())]
    LinkUnsavable {
        path: PathBuf,
        source: windows::core::Error,
    },
}

/// What an operation off Windows tried to do with a link.
#[derive(Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Access {
    Read,
    Write,
}

/// The verb `access` is worded with.
fn verb(access: &Access) -> &'static str {
    match access {
        Access::Read => "read",
        Access::Write => "write",
    }
}

#[cfg(test)]
mod tests {
    use super::{Access, Error};
    use std::io;
    use std::path::PathBuf;

    #[test]
    fn words_a_write_off_windows() {
        let error = Error::OffWindows {
            path: PathBuf::from("Ping.lnk"),
            access: Access::Write,
        };
        assert_eq!(
            error.to_string(),
            "can't write Ping.lnk: dsc-shortcut manages Windows shortcuts only"
        );
    }

    #[test]
    fn words_a_read_off_windows() {
        let error = Error::OffWindows {
            path: PathBuf::from("Ping.lnk"),
            access: Access::Read,
        };
        assert_eq!(
            error.to_string(),
            "can't read Ping.lnk: dsc-shortcut manages Windows shortcuts only"
        );
    }

    #[test]
    fn words_an_uncreatable_directory() {
        let error = Error::ParentUncreatable {
            path: PathBuf::from("Links"),
            source: io::Error::other("access denied"),
        };
        assert_eq!(error.to_string(), "couldn't create Links");
    }

    #[test]
    fn words_an_undeletable_link() {
        let error = Error::Undeletable {
            path: PathBuf::from("Ping.lnk"),
            source: io::Error::other("access denied"),
        };
        assert_eq!(error.to_string(), "couldn't remove Ping.lnk");
    }
}
