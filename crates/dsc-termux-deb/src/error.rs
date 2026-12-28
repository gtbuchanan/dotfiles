//! Why a `Dotfiles.Termux/Deb` operation failed, as data, with each message
//! wording only its own part and leaving its cause to its source.

use std::ffi::OsString;
use std::io;
use std::path::PathBuf;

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
    /// apt-get run with `args` failed, after printing `printed` to its
    /// stderr.
    #[error("apt-get {} failed: {printed}", joined(args))]
    AptGetFailed {
        args: Vec<OsString>,
        printed: String,
    },
    /// The `.deb` at `path` must be installed and `path` is relative.
    #[error("{} isn't an absolute path", path.display())]
    RelativePath { path: PathBuf },
    /// Installing the `.deb` at `path` left `package` at `installed`
    /// rather than `wanted`; `None` where it left none.
    #[error(
        "installing {} left {package} at {}, not {wanted}",
        path.display(),
        installed.as_deref().unwrap_or("nothing")
    )]
    WrongVersion {
        path: PathBuf,
        package: String,
        installed: Option<String>,
        wanted: String,
    },
}

/// `args` as a command line would show them, each lossily as UTF-8.
fn joined(args: &[OsString]) -> String {
    args.iter()
        .map(|arg| arg.to_string_lossy())
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::Error;
    use std::path::PathBuf;

    #[test]
    fn words_a_tool_that_could_not_run() {
        let error = Error::ToolUnrunnable {
            tool: "dpkg-deb",
            source: std::io::Error::other("not found"),
        };
        assert_eq!(error.to_string(), "couldn't run dpkg-deb");
    }

    #[test]
    fn words_a_failed_apt_get_with_its_arguments() {
        let error = Error::AptGetFailed {
            args: vec!["install".into(), "-y".into(), "/d/tool.deb".into()],
            printed: "E: broken".to_owned(),
        };
        assert_eq!(
            error.to_string(),
            "apt-get install -y /d/tool.deb failed: E: broken"
        );
    }

    #[test]
    fn words_a_relative_path() {
        let error = Error::RelativePath {
            path: PathBuf::from("claude-code-termux.deb"),
        };
        assert_eq!(
            error.to_string(),
            "claude-code-termux.deb isn't an absolute path"
        );
    }

    #[test]
    fn words_the_version_an_install_left() {
        let error = Error::WrongVersion {
            path: PathBuf::from("/tmp/tool.deb"),
            package: "tool".to_owned(),
            installed: Some("0.9.0".to_owned()),
            wanted: "1.0.0".to_owned(),
        };
        assert_eq!(
            error.to_string(),
            "installing /tmp/tool.deb left tool at 0.9.0, not 1.0.0"
        );
    }

    #[test]
    fn words_an_install_that_left_nothing() {
        let error = Error::WrongVersion {
            path: PathBuf::from("/tmp/tool.deb"),
            package: "tool".to_owned(),
            installed: None,
            wanted: "1.0.0".to_owned(),
        };
        assert_eq!(
            error.to_string(),
            "installing /tmp/tool.deb left tool at nothing, not 1.0.0"
        );
    }
}
