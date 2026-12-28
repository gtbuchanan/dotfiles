//! Why a `Dotfiles.Termux/Package` operation failed, as data, with each
//! message wording only its own part and leaving its cause to its source.

use std::io;

/// Why an operation failed.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// `tool` couldn't be run.
    #[error("couldn't run {tool}")]
    ToolUnrunnable {
        tool: &'static str,
        source: io::Error,
    },
    /// pkg run with `args` failed, after printing `printed` to its stderr.
    #[error("pkg {} failed: {printed}", args.join(" "))]
    PkgFailed { args: Vec<String>, printed: String },
    /// `pkg install` left `packages` missing.
    #[error("pkg install left {} missing", packages.join(" "))]
    StillMissing { packages: Vec<String> },
}

#[cfg(test)]
mod tests {
    use super::Error;

    #[test]
    fn words_a_tool_that_could_not_run() {
        let error = Error::ToolUnrunnable {
            tool: "dpkg-query",
            source: std::io::Error::other("not found"),
        };
        assert_eq!(error.to_string(), "couldn't run dpkg-query");
    }

    #[test]
    fn words_a_failed_pkg_with_its_arguments() {
        let error = Error::PkgFailed {
            args: vec!["install".to_owned(), "-y".to_owned(), "proot".to_owned()],
            printed: "E: broken".to_owned(),
        };
        assert_eq!(error.to_string(), "pkg install -y proot failed: E: broken");
    }

    #[test]
    fn words_the_packages_an_install_left_missing() {
        let error = Error::StillMissing {
            packages: vec!["proot".to_owned(), "libicu-glibc".to_owned()],
        };
        assert_eq!(
            error.to_string(),
            "pkg install left proot libicu-glibc missing"
        );
    }
}
