//! `dsc-claude-mcp-server`: the `Dotfiles/ClaudeMcpServer` DSC resource,
//! which keeps one of Claude Code's user-scope MCP servers registered as
//! declared, or unregistered. dsc runs it per instance as `get`, `test` or
//! `set`, passing the instance as JSON; see
//! dsc-claude-mcp-server.dsc.resource.json beside this crate's manifest.

use dotfiles_dsc_claude_mcp_server::config_file;
use dotfiles_dsc_claude_mcp_server::effects::Effects;
use dotfiles_dsc_claude_mcp_server::resource::ClaudeMcpServer;
use std::path::PathBuf;
use std::process::{Command, ExitCode};

/// The resource's effects as the binary has them: Claude's config file where
/// `CLAUDE_CONFIG_DIR` or the home directory puts it, and `claude` as PATH
/// finds it.
struct Live;

impl Effects for Live {
    fn config(&self) -> Result<Option<String>, String> {
        let config_dir = std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from);
        let home = std::env::home_dir().ok_or("can't find the home directory")?;
        let path = config_file(config_dir.as_deref(), &home);
        match std::fs::read_to_string(&path) {
            Ok(contents) => Ok(Some(contents)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(format!("couldn't read {}: {error}", path.display())),
        }
    }

    /// Runs `claude` with `args`, keeping its output off this process's
    /// stdout, which dsc reads as the result. `claude` is found through PATH
    /// as `which` resolves it, so a `claude.exe` serves on Windows.
    fn claude(&self, args: &[String]) -> Result<(), String> {
        let program =
            which::which("claude").map_err(|error| format!("couldn't find claude: {error}"))?;
        let mut command = Command::new(program);
        command.args(args);
        /* On Android, `claude mcp` signals its whole process group as it
         * exits, which would take this process and dsc with it. */
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        let output = command
            .output()
            .map_err(|error| format!("couldn't run claude: {error}"))?;
        if output.status.success() {
            Ok(())
        } else {
            Err(format!(
                "claude {} failed: {}",
                args.join(" "),
                String::from_utf8_lossy(&output.stderr).trim()
            ))
        }
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run(
        "dsc-claude-mcp-server",
        &ClaudeMcpServer::new(Live),
        String::clone,
    )
}
