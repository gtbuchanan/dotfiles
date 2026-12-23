//! `dsc-mise-install`: the `Dotfiles/MiseInstall` DSC resource, which keeps
//! every tool the global mise config pins installed. dsc runs it per instance
//! as `get`, `test` or `set`, passing the instance as JSON; see
//! dsc-mise-install.dsc.resource.json beside this crate's manifest.

use dotfiles_dsc_mise_install::missing_tools;
use dotfiles_dsc_resource::Resource;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Output};

/// One instance of the resource, as dsc passes it and as it's reported back.
/// It has nothing to ask for: the pins are the global mise config's.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Instance {
    /// Reported, never asked for: each pinned tool not installed, as
    /// `tool@version`, so a set that installs one shows as a change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    missing: Option<Vec<String>>,
    #[serde(
        rename = "_inDesiredState",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    in_desired_state: Option<bool>,
}

/// Runs mise from `home` with `args`, keeping its output off this process's
/// stdout, which dsc reads as the result. From home, only the global config
/// is in scope, as a project's would pull its whole toolchain.
fn mise(home: &Path, args: &[&str]) -> Result<Output, String> {
    Command::new("mise")
        .arg("-C")
        .arg(home)
        .args(args)
        .output()
        .map_err(|error| format!("couldn't run mise: {error}"))
}

/// `output`'s stderr, trimmed, for an error message.
fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).trim().to_owned()
}

/// Each pinned tool not installed, as mise's listing names them. The one
/// listing decides both whether anything is missing and what, so the two
/// can't disagree; a pin `mise install` skips stays named, and fails `set`.
fn missing(home: &Path) -> Result<Vec<String>, String> {
    let listing = mise(home, &["ls", "--missing", "--json"])?;
    if !listing.status.success() {
        return Err(format!("mise ls failed: {}", stderr(&listing)));
    }
    missing_tools(&String::from_utf8_lossy(&listing.stdout))
}

/// The state to report: the pinned tools not installed, and with `tested`,
/// whether that is none.
fn state(missing: Vec<String>, tested: bool) -> Instance {
    Instance {
        in_desired_state: tested.then_some(missing.is_empty()),
        missing: Some(missing),
    }
}

/// The resource: every tool the global mise config pins, installed. It holds
/// the home directory mise runs from.
struct MiseInstall {
    home: PathBuf,
}

impl Resource for MiseInstall {
    type Instance = Instance;

    fn get(&self, _instance: &Instance) -> Result<Instance, String> {
        Ok(state(missing(&self.home)?, false))
    }

    fn test(&self, _instance: &Instance) -> Result<Instance, String> {
        Ok(state(missing(&self.home)?, true))
    }

    fn set(&self, _instance: &Instance) -> Result<Instance, String> {
        if missing(&self.home)?.is_empty() {
            return Ok(state(Vec::new(), false));
        }
        let install = mise(&self.home, &["install"])?;
        if !install.status.success() {
            return Err(format!("mise install failed: {}", stderr(&install)));
        }
        let left = missing(&self.home)?;
        if left.is_empty() {
            Ok(state(left, false))
        } else {
            Err(format!("mise install left {} missing", left.join(", ")))
        }
    }
}

fn main() -> ExitCode {
    let Some(home) = std::env::home_dir() else {
        eprintln!("dsc-mise-install: can't find the home directory");
        return ExitCode::FAILURE;
    };
    dotfiles_dsc_resource::run("dsc-mise-install", &MiseInstall { home })
}
