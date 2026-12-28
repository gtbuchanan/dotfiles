//! Why a `Dotfiles.Windows/VSComponents` operation failed, as data, with
//! each message wording only its own part and leaving its cause to its
//! source.

use crate::Unsettled;
use std::io;

/// Why an operation failed.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// `ProgramFiles(x86)`, which holds the installer's directory, isn't
    /// set.
    #[error("ProgramFiles(x86) isn't set")]
    ProgramFilesX86Unset,
    /// The installer's `tool`, vswhere or setup, couldn't be run.
    #[error("couldn't run {tool}")]
    ToolUnrunnable {
        tool: &'static str,
        source: io::Error,
    },
    /// vswhere failed, after printing `printed` to its stderr.
    #[error("vswhere failed: {printed}")]
    VswhereFailed { printed: String },
    /// vswhere printed something other than its JSON.
    #[error("couldn't read vswhere's output")]
    VswhereOutputUnreadable { source: serde_json::Error },
    /// More than one installation of `product` from `channel`, so nothing
    /// says which to change.
    #[error("more than one installation of {product} from {channel}")]
    Ambiguous { product: String, channel: String },
    /// The installation at `path` is incomplete, so its packages can't be
    /// trusted.
    #[error("the installation at {path} is incomplete; repair it in the Visual Studio Installer")]
    Incomplete { path: String },
    /// The instance asks for components and no installation of `product`
    /// from `channel` exists.
    #[error("{product} isn't installed from {channel}")]
    NotInstalled { product: String, channel: String },
    /// The installer exited with `code`, after printing `printed`.
    #[error("{}", installer_failure(&format!("failed with exit code {code}"), printed))]
    InstallerFailed { code: i32, printed: String },
    /// A signal ended the installer, after it printed `printed`.
    #[error("{}", installer_failure("was ended by a signal", printed))]
    InstallerKilled { printed: String },
    /// `set` left these components as it found them.
    #[error("the Visual Studio installer left {}", left(.0))]
    Unsettled(Unsettled),
}

/// The installer's failure, `ended` as it did, with what it printed and
/// where its logs are, since it often prints nothing.
fn installer_failure(ended: &str, printed: &str) -> String {
    let printed = if printed.is_empty() {
        String::new()
    } else {
        format!(": {printed}")
    };
    format!(
        "the Visual Studio installer {ended}{printed} (its logs are the dd_*.log files in %TEMP%)"
    )
}

/// The components `unsettled` names, and the state they were left in.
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
    fn words_an_installer_tool_that_could_not_run() {
        let error = Error::ToolUnrunnable {
            tool: "setup",
            source: std::io::Error::other("not found"),
        };
        assert_eq!(error.to_string(), "couldn't run setup");
    }

    #[test]
    fn words_an_installer_failure_with_what_it_printed() {
        let error = Error::InstallerFailed {
            code: 8006,
            printed: "Visual Studio is running".to_owned(),
        };
        assert_eq!(
            error.to_string(),
            "the Visual Studio installer failed with exit code 8006: Visual Studio is running (its logs are the dd_*.log files in %TEMP%)"
        );
    }

    #[test]
    fn points_at_the_logs_when_the_installer_printed_nothing() {
        let error = Error::InstallerFailed {
            code: 1,
            printed: String::new(),
        };
        assert_eq!(
            error.to_string(),
            "the Visual Studio installer failed with exit code 1 (its logs are the dd_*.log files in %TEMP%)"
        );
    }

    #[test]
    fn words_an_installer_a_signal_ended() {
        let error = Error::InstallerKilled {
            printed: String::new(),
        };
        assert_eq!(
            error.to_string(),
            "the Visual Studio installer was ended by a signal (its logs are the dd_*.log files in %TEMP%)"
        );
    }

    #[test]
    fn words_an_incomplete_installation() {
        let error = Error::Incomplete {
            path: "C:\\VS\\p".to_owned(),
        };
        assert_eq!(
            error.to_string(),
            "the installation at C:\\VS\\p is incomplete; repair it in the Visual Studio Installer"
        );
    }

    #[test]
    fn words_more_than_one_installation() {
        let error = Error::Ambiguous {
            product: "Microsoft.VisualStudio.Product.BuildTools".to_owned(),
            channel: "VisualStudio.17.Release".to_owned(),
        };
        assert_eq!(
            error.to_string(),
            "more than one installation of Microsoft.VisualStudio.Product.BuildTools from VisualStudio.17.Release"
        );
    }

    #[test]
    fn words_a_product_that_is_not_installed() {
        let error = Error::NotInstalled {
            product: "Microsoft.VisualStudio.Product.BuildTools".to_owned(),
            channel: "VisualStudio.17.Release".to_owned(),
        };
        assert_eq!(
            error.to_string(),
            "Microsoft.VisualStudio.Product.BuildTools isn't installed from VisualStudio.17.Release"
        );
    }

    #[test]
    fn words_the_components_an_install_left_uninstalled() {
        let error = Error::Unsettled(Unsettled::Missing(vec!["A.B".to_owned(), "C.D".to_owned()]));
        assert_eq!(
            error.to_string(),
            "the Visual Studio installer left A.B C.D uninstalled"
        );
    }

    #[test]
    fn words_the_components_an_uninstall_left_installed() {
        let error = Error::Unsettled(Unsettled::Present(vec!["A.B".to_owned()]));
        assert_eq!(
            error.to_string(),
            "the Visual Studio installer left A.B installed"
        );
    }
}
