//! Why a `Dotfiles/WinGetPackage` operation failed, as data, with each
//! message wording only its own part and leaving its cause to its source.

use crate::{Unsettled, ids};
use std::io;
use std::path::PathBuf;

/// Why an operation failed.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// winget couldn't be run.
    #[error("couldn't run winget")]
    WingetUnrunnable { source: io::Error },
    /// winget run with `args` failed, after printing `printed` to its
    /// stdout.
    #[error("winget {} failed: {printed}", args.join(" "))]
    WingetFailed { args: Vec<String>, printed: String },
    /// The document `winget import` reads couldn't be written to `path`.
    #[error("couldn't write {}", path.display())]
    ImportUnwritable { path: PathBuf, source: io::Error },
    /// `winget list` exited with `code`, neither of the two it answers
    /// with, after printing `printed`.
    #[error("winget list failed with 0x{code:08X}: {printed}")]
    ListFailed { code: u32, printed: String },
    /// `winget list` exited without a code, after printing `printed`.
    #[error("winget list was killed: {printed}")]
    ListKilled { printed: String },
    /// `winget source export` describes no source named `name`.
    #[error("winget has no source named {name}")]
    NoSource { name: String },
    /// `set` left these packages as it found them.
    #[error("winget left {}", left(.0))]
    Unsettled(Unsettled),
}

/// The packages `unsettled` names, and the state they were left in.
fn left(unsettled: &Unsettled) -> String {
    let state = match unsettled {
        Unsettled::Missing(_) => "uninstalled",
        Unsettled::Present(_) => "installed",
    };
    format!("{} {state}", ids(unsettled).join(" "))
}

#[cfg(test)]
mod tests {
    use super::Error;
    use crate::{Package, Unsettled};

    #[test]
    fn words_an_import_document_it_could_not_write() {
        let error = Error::ImportUnwritable {
            path: "/tmp/import.json".into(),
            source: std::io::Error::other("disk full"),
        };
        assert_eq!(error.to_string(), "couldn't write /tmp/import.json");
    }

    #[test]
    fn words_winget_that_could_not_run() {
        let error = Error::WingetUnrunnable {
            source: std::io::Error::other("not found"),
        };
        assert_eq!(error.to_string(), "couldn't run winget");
    }

    #[test]
    fn words_a_failed_run_with_its_arguments() {
        let error = Error::WingetFailed {
            args: vec!["uninstall".to_owned(), "Git.Git".to_owned()],
            printed: "No installed package found".to_owned(),
        };
        assert_eq!(
            error.to_string(),
            "winget uninstall Git.Git failed: No installed package found"
        );
    }

    #[test]
    fn words_a_failed_list_with_its_code_in_hex() {
        let error = Error::ListFailed {
            code: 0x8A15_0014,
            printed: "boom".to_owned(),
        };
        assert_eq!(
            error.to_string(),
            "winget list failed with 0x8A150014: boom"
        );
    }

    #[test]
    fn words_a_killed_list() {
        let error = Error::ListKilled {
            printed: "boom".to_owned(),
        };
        assert_eq!(error.to_string(), "winget list was killed: boom");
    }

    #[test]
    fn words_a_missing_source() {
        let error = Error::NoSource {
            name: "msstore".to_owned(),
        };
        assert_eq!(error.to_string(), "winget has no source named msstore");
    }

    #[test]
    fn words_the_packages_an_install_left_uninstalled() {
        let error = Error::Unsettled(Unsettled::Missing(vec![Package::Id("Git.Git".to_owned())]));
        assert_eq!(error.to_string(), "winget left Git.Git uninstalled");
    }
}
