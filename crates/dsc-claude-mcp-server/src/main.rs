//! `dsc-claude-mcp-server`: the `Dotfiles/ClaudeMcpServer` DSC resource,
//! which keeps one of Claude Code's user-scope MCP servers registered as
//! declared, or unregistered. dsc runs it per instance as `get`, `test` or
//! `set`, passing the instance as JSON; see
//! dsc-claude-mcp-server.dsc.resource.json beside this crate's manifest.

use dotfiles_dsc_claude_mcp_server::config_file;
use dotfiles_dsc_claude_mcp_server::effects::Effects;
use dotfiles_dsc_claude_mcp_server::error::Error;
use dotfiles_dsc_claude_mcp_server::resource::ClaudeMcpServer;
use std::path::PathBuf;
use std::process::{Command, ExitCode};

/// `error` as the line dsc shows.
fn render_error(error: &Error) -> String {
    match error {
        Error::NoHome => "can't find the home directory".to_owned(),
        Error::ConfigUnreadable { path, source } => {
            format!("couldn't read {}: {source}", path.display())
        }
        Error::ConfigUnparsable { source } => format!("couldn't read Claude's config: {source}"),
        Error::ClaudeMissing { source } => format!("couldn't find claude: {source}"),
        Error::ClaudeUnrunnable { source } => format!("couldn't run claude: {source}"),
        Error::ClaudeFailed { args, printed } => {
            format!("claude {} failed: {printed}", args.join(" "))
        }
        Error::NoDefinition => "a server to keep registered needs its definition".to_owned(),
        Error::NotHeldAsDeclared { name } => {
            format!("Claude doesn't hold {name} as declared after registering it")
        }
    }
}

/// The resource's effects as the binary has them: Claude's config file where
/// `CLAUDE_CONFIG_DIR` or the home directory puts it, and `claude` as PATH
/// finds it.
struct Live;

impl Effects for Live {
    fn config(&self) -> Result<Option<String>, Error> {
        let config_dir = std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from);
        let home = std::env::home_dir().ok_or(Error::NoHome)?;
        let path = config_file(config_dir.as_deref(), &home);
        match std::fs::read_to_string(&path) {
            Ok(contents) => Ok(Some(contents)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(source) => Err(Error::ConfigUnreadable { path, source }),
        }
    }

    /// Runs `claude` with `args`, keeping its output off this process's
    /// stdout, which dsc reads as the result. `claude` is found through PATH
    /// as `which` resolves it, so a `claude.exe` serves on Windows.
    fn claude(&self, args: &[String]) -> Result<(), Error> {
        let program = which::which("claude").map_err(|source| Error::ClaudeMissing { source })?;
        let mut command = Command::new(program);
        command.args(args);
        /* On Android, `claude mcp` signals its whole process group as it
         * exits, which would take this process and dsc with it. */
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        let output = command
            .output()
            .map_err(|source| Error::ClaudeUnrunnable { source })?;
        if output.status.success() {
            Ok(())
        } else {
            Err(Error::ClaudeFailed {
                args: args.to_vec(),
                printed: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
            })
        }
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run(
        "dsc-claude-mcp-server",
        &ClaudeMcpServer::new(Live),
        render_error,
    )
}

#[cfg(test)]
mod tests {
    use super::render_error;
    use dotfiles_dsc_claude_mcp_server::error::Error;

    #[test]
    fn words_a_failed_run_with_its_arguments() {
        let error = Error::ClaudeFailed {
            args: vec!["mcp".to_owned(), "remove".to_owned(), "docs".to_owned()],
            printed: "No MCP server found".to_owned(),
        };
        assert_eq!(
            render_error(&error),
            "claude mcp remove docs failed: No MCP server found"
        );
    }

    #[test]
    fn words_a_config_it_could_not_read_with_its_path() {
        let error = Error::ConfigUnreadable {
            path: "/home/me/.claude.json".into(),
            source: std::io::Error::other("denied"),
        };
        assert_eq!(
            render_error(&error),
            "couldn't read /home/me/.claude.json: denied"
        );
    }

    #[test]
    fn words_no_home_directory() {
        assert_eq!(
            render_error(&Error::NoHome),
            "can't find the home directory"
        );
    }
}
