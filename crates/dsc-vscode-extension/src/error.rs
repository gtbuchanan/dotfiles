//! Why a `Dotfiles/VSCodeExtension` operation failed, as data, with each
//! message wording only its own part and leaving its cause to its source.

use crate::Unsettled;
use std::io;

/// Why an operation failed.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// `code` couldn't be run.
    #[error("couldn't run code")]
    CodeUnrunnable { source: io::Error },
    /// `code` run with `args` failed, after printing `printed`: its stderr,
    /// or its stdout where stderr is empty.
    #[error("code {} failed: {printed}", args.join(" "))]
    CodeFailed { args: Vec<String>, printed: String },
    /// The instance asks for extensions and VS Code isn't on PATH.
    #[error("couldn't find code on PATH")]
    NoCode,
    /// `set` left these extensions as it found them.
    #[error("code left {}", left(.0))]
    Unsettled(Unsettled),
}

/// The extensions `unsettled` names, and the state they were left in.
fn left(unsettled: &Unsettled) -> String {
    let state = match unsettled {
        Unsettled::Missing(_) => "uninstalled",
        Unsettled::Present(_) => "installed",
    };
    format!("{} {state}", unsettled.items().join(" "))
}

#[cfg(test)]
mod tests {
    use super::Error;
    use crate::Unsettled;

    #[test]
    fn words_a_failed_run_with_its_arguments() {
        let error = Error::CodeFailed {
            args: vec!["--install-extension".to_owned(), "bad.id".to_owned()],
            printed: "Extension 'bad.id' not found.".to_owned(),
        };
        assert_eq!(
            error.to_string(),
            "code --install-extension bad.id failed: Extension 'bad.id' not found."
        );
    }

    #[test]
    fn words_code_that_could_not_run() {
        let error = Error::CodeUnrunnable {
            source: std::io::Error::other("denied"),
        };
        assert_eq!(error.to_string(), "couldn't run code");
    }

    #[test]
    fn words_code_missing_from_path() {
        assert_eq!(Error::NoCode.to_string(), "couldn't find code on PATH");
    }

    #[test]
    fn words_the_extensions_an_uninstall_left_installed() {
        let error = Error::Unsettled(Unsettled::Present(vec!["a.a".to_owned(), "b.b".to_owned()]));
        assert_eq!(error.to_string(), "code left a.a b.b installed");
    }
}
