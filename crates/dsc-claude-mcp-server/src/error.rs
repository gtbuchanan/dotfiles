//! Why a `Dotfiles/ClaudeMcpServer` operation failed, as data, with each
//! message wording only its own part and leaving its cause to its source.

use std::io;
use std::path::PathBuf;

/// Why an operation failed.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The home directory, which holds Claude's config by default, couldn't
    /// be found.
    #[error("can't find the home directory")]
    NoHome,
    /// Claude's config at `path` couldn't be read.
    #[error("couldn't read {}", path.display())]
    ConfigUnreadable { path: PathBuf, source: io::Error },
    /// Claude's config isn't JSON.
    #[error("couldn't read Claude's config")]
    ConfigUnparsable { source: serde_json::Error },
    /// No `claude` was found on PATH.
    #[error("couldn't find claude")]
    ClaudeMissing { source: which::Error },
    /// `claude` couldn't be run.
    #[error("couldn't run claude")]
    ClaudeUnrunnable { source: io::Error },
    /// `claude` run with `args` failed, after printing `printed` to its
    /// stderr.
    #[error("claude {} failed: {printed}", args.join(" "))]
    ClaudeFailed { args: Vec<String>, printed: String },
    /// An instance keeps a server registered without defining it.
    #[error("a server to keep registered needs its definition")]
    NoDefinition,
    /// Claude doesn't hold server `name` as declared after `set` registered
    /// it.
    #[error("Claude doesn't hold {name} as declared after registering it")]
    NotHeldAsDeclared { name: String },
}

#[cfg(test)]
mod tests {
    use super::Error;

    #[test]
    fn words_a_failed_run_with_its_arguments() {
        let error = Error::ClaudeFailed {
            args: vec!["mcp".to_owned(), "remove".to_owned(), "docs".to_owned()],
            printed: "No MCP server found".to_owned(),
        };
        assert_eq!(
            error.to_string(),
            "claude mcp remove docs failed: No MCP server found"
        );
    }

    #[test]
    fn words_a_config_it_could_not_read_with_its_path() {
        let error = Error::ConfigUnreadable {
            path: "/home/me/.claude.json".into(),
            source: std::io::Error::other("denied"),
        };
        assert_eq!(error.to_string(), "couldn't read /home/me/.claude.json");
    }

    #[test]
    fn words_no_home_directory() {
        assert_eq!(Error::NoHome.to_string(), "can't find the home directory");
    }

    #[test]
    fn words_claude_that_could_not_run() {
        let error = Error::ClaudeUnrunnable {
            source: std::io::Error::other("denied"),
        };
        assert_eq!(error.to_string(), "couldn't run claude");
    }

    #[test]
    fn words_a_server_without_a_definition() {
        assert_eq!(
            Error::NoDefinition.to_string(),
            "a server to keep registered needs its definition"
        );
    }

    #[test]
    fn words_a_server_claude_does_not_hold_as_declared() {
        let error = Error::NotHeldAsDeclared {
            name: "docs".to_owned(),
        };
        assert_eq!(
            error.to_string(),
            "Claude doesn't hold docs as declared after registering it"
        );
    }
}
