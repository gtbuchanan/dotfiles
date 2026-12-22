//! `dsc-termux-deb`: the `Dotfiles.Termux/Deb` DSC resource, which keeps one
//! package installed from a local `.deb` at a pinned version. dsc runs it per
//! instance as `get`, `test` or `set`, passing the instance as JSON; see
//! dsc-termux-deb.dsc.resource.json beside this crate's manifest.

use dotfiles_dsc_resource::Resource;
use dotfiles_dsc_termux_deb::{QUERY_FORMAT, install_commands, installed_version};
use serde::{Deserialize, Serialize};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Output};

/// One instance of the resource, as dsc passes it and as it's reported back.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Instance {
    package: String,
    version: String,
    path: PathBuf,
    /// Reported, never asked for: the version installed now, absent when the
    /// package isn't, so a set that changes it shows as a change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    installed: Option<String>,
    #[serde(
        rename = "_inDesiredState",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    in_desired_state: Option<bool>,
}

/// Runs `command`, keeping its output off this process's stdout, which dsc
/// reads as the result.
fn run(command: &mut Command, what: &str) -> Result<Output, String> {
    command
        .output()
        .map_err(|error| format!("couldn't run {what}: {error}"))
}

/// Runs apt-get with `args`, failing with its stderr when it does. dsc gives
/// it no terminal, so apt-get is told not to ask.
fn apt_get(args: &[OsString]) -> Result<(), String> {
    let output = run(
        Command::new("apt-get")
            .args(args)
            .env("DEBIAN_FRONTEND", "noninteractive"),
        "apt-get",
    )?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!(
            "apt-get {} failed: {}",
            args.iter()
                .map(|arg| arg.to_string_lossy())
                .collect::<Vec<_>>()
                .join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

/// Installs the `.deb` at `path`, running each command `install_commands`
/// chooses until one fails.
fn install(path: &Path) -> Result<(), String> {
    install_commands(path)?
        .iter()
        .try_for_each(|args| apt_get(args))
}

impl Instance {
    /// The version of this instance's package installed now. `dpkg-query`
    /// exits nonzero for a package it doesn't know, so only a failure to run
    /// it is an error.
    fn installed(&self) -> Result<Option<String>, String> {
        let output = run(
            Command::new("dpkg-query")
                .arg("-W")
                .arg(format!("-f={QUERY_FORMAT}"))
                .arg(&self.package),
            "dpkg-query",
        )?;
        Ok(installed_version(&String::from_utf8_lossy(&output.stdout)))
    }

    /// This instance as installed now.
    fn actual(&self) -> Result<Instance, String> {
        let installed = self.installed()?;
        Ok(Instance {
            package: self.package.clone(),
            version: self.version.clone(),
            path: self.path.clone(),
            in_desired_state: Some(installed.as_ref() == Some(&self.version)),
            installed,
        })
    }
}

/// The resource: one package installed from a local `.deb`, as `Instance`
/// describes.
struct Deb;

impl Resource for Deb {
    type Instance = Instance;

    fn get(&self, instance: &Instance) -> Result<Instance, String> {
        let mut state = instance.actual()?;
        state.in_desired_state = None;
        Ok(state)
    }

    fn test(&self, instance: &Instance) -> Result<Instance, String> {
        instance.actual()
    }

    fn set(&self, instance: &Instance) -> Result<Instance, String> {
        if instance.installed()?.as_ref() != Some(&instance.version) {
            install(&instance.path)?;
        }
        let mut state = instance.actual()?;
        if state.in_desired_state == Some(true) {
            state.in_desired_state = None;
            Ok(state)
        } else {
            Err(format!(
                "installing {} left {} at {}, not {}",
                instance.path.display(),
                instance.package,
                state.installed.as_deref().unwrap_or("nothing"),
                instance.version
            ))
        }
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run("dsc-termux-deb", &Deb)
}
