//! `dsc-claude-mcp-server`: the `Dotfiles/ClaudeMcpServer` DSC resource,
//! which keeps one of Claude Code's user-scope MCP servers registered as
//! declared, or unregistered. dsc runs it per instance as `get`, `test` or
//! `set`, passing the instance as JSON; see
//! dsc-claude-mcp-server.dsc.resource.json beside this crate's manifest.

use dotfiles_dsc_claude_mcp_server::{Desired, Server, commands, config_file, settled, stored};
use dotfiles_dsc_resource::Resource;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::process::{Command, ExitCode};

/// One instance of the resource, as dsc passes it and as it's reported back.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Instance {
    /// The name Claude registers the server under.
    name: String,
    /// The definition `claude mcp add-json` takes. Reported as Claude holds
    /// it now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    server: Option<Server>,
    /// Whether the server is kept registered. Reported false while it isn't.
    #[serde(
        rename = "_exist",
        default = "dotfiles_dsc_resource::default_true",
        skip_serializing_if = "dotfiles_dsc_resource::is_true"
    )]
    exist: bool,
    #[serde(
        rename = "_inDesiredState",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    in_desired_state: Option<bool>,
}

impl Instance {
    fn desired(&self) -> Result<Desired, String> {
        match (&self.server, self.exist) {
            (Some(server), true) => Ok(Desired::Present(server.clone())),
            (None, true) => Err("a server to keep registered needs its definition".to_owned()),
            (_, false) => Ok(Desired::Absent),
        }
    }

    /// This instance as Claude holds it now.
    fn report(&self, held: Option<Server>, in_desired_state: Option<bool>) -> Self {
        Self {
            name: self.name.clone(),
            exist: held.is_some(),
            server: held,
            in_desired_state,
        }
    }
}

/// The server Claude holds under `name` now.
fn observe(name: &str) -> Result<Option<Server>, String> {
    let config_dir = std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from);
    let home = std::env::home_dir().ok_or("can't find the home directory")?;
    let path = config_file(config_dir.as_deref(), &home);
    let contents = match std::fs::read_to_string(&path) {
        Ok(contents) => Some(contents),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(format!("couldn't read {}: {error}", path.display())),
    };
    stored(contents.as_deref(), name)
}

/// Runs `claude` with `args`, keeping its output off this process's stdout,
/// which dsc reads as the result. `claude` is found through PATH as `which`
/// resolves it, so a `claude.exe` serves on Windows.
fn claude(args: &[String]) -> Result<(), String> {
    let program =
        which::which("claude").map_err(|error| format!("couldn't find claude: {error}"))?;
    let mut command = Command::new(program);
    command.args(args);
    /* On Android, `claude mcp` signals its whole process group as it exits,
     * which would take this process and dsc with it. */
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

/// The resource: one user-scope MCP server, as `Instance` describes.
struct ClaudeMcpServer;

impl Resource for ClaudeMcpServer {
    type Instance = Instance;

    fn get(&self, instance: &Instance) -> Result<Instance, String> {
        Ok(instance.report(observe(&instance.name)?, None))
    }

    fn test(&self, instance: &Instance) -> Result<Instance, String> {
        let desired = instance.desired()?;
        let held = observe(&instance.name)?;
        let current = settled(&desired, held.as_ref());
        Ok(instance.report(held, Some(current)))
    }

    fn set(&self, instance: &Instance) -> Result<Instance, String> {
        let desired = instance.desired()?;
        let before = observe(&instance.name)?;
        for args in commands(&instance.name, &desired, before.as_ref()) {
            claude(&args)?;
        }
        let after = observe(&instance.name)?;
        if !settled(&desired, after.as_ref()) {
            return Err(format!(
                "Claude doesn't hold {} as declared after registering it",
                instance.name
            ));
        }
        Ok(instance.report(after, None))
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run("dsc-claude-mcp-server", &ClaudeMcpServer)
}
