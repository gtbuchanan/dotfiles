//! Why a `Dotfiles.Windows/AppExecutionAlias` operation failed, as data,
//! with each message wording only its own part and leaving its cause to its
//! source.

use std::io;
use std::path::PathBuf;

/// Why an operation failed.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// `LOCALAPPDATA` isn't set, so no alias has a path.
    #[error("LOCALAPPDATA isn't set")]
    NoLocalAppData,
    /// The instance's name is anything but one file name.
    #[error("{name} isn't an alias's file name")]
    NotAFileName { name: String },
    /// Off Windows, where no path holds an alias.
    #[error(
        "can't read {}: dsc-app-alias manages Windows app execution aliases only",
        path.display()
    )]
    OffWindows { path: PathBuf },
    /// What's at `path` couldn't be read.
    #[error("couldn't read {}", path.display())]
    Unreadable { path: PathBuf, source: io::Error },
    /// The alias at `path` couldn't be removed.
    #[error("couldn't remove {}", path.display())]
    Undeletable { path: PathBuf, source: io::Error },
    /// The instance wants an alias that isn't there, which only the app that
    /// owns it can install.
    #[error("can't create an app execution alias: the app that owns it installs it")]
    AliasUncreatable,
}

#[cfg(test)]
mod tests {
    use super::Error;
    use std::io;
    use std::path::PathBuf;

    #[test]
    fn words_an_unreadable_path() {
        let error = Error::Unreadable {
            path: PathBuf::from("wt.exe"),
            source: io::Error::other("access denied"),
        };
        assert_eq!(error.to_string(), "couldn't read wt.exe");
    }

    #[test]
    fn words_an_undeletable_alias() {
        let error = Error::Undeletable {
            path: PathBuf::from("wt.exe"),
            source: io::Error::other("access denied"),
        };
        assert_eq!(error.to_string(), "couldn't remove wt.exe");
    }

    #[test]
    fn words_a_read_off_windows() {
        let error = Error::OffWindows {
            path: PathBuf::from("wt.exe"),
        };
        assert_eq!(
            error.to_string(),
            "can't read wt.exe: dsc-app-alias manages Windows app execution aliases only"
        );
    }

    #[test]
    fn words_an_alias_it_cannot_create() {
        assert_eq!(
            Error::AliasUncreatable.to_string(),
            "can't create an app execution alias: the app that owns it installs it"
        );
    }
}
