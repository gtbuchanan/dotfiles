//! `dsc-termux-package`: the `Dotfiles.Termux/Package` DSC resource, which
//! keeps a list of Termux packages installed. dsc runs it per instance as
//! `get`, `test` or `set`, passing the instance as JSON; see
//! dsc-termux-package.dsc.resource.json beside this crate's manifest.

use dotfiles_dsc_resource::Resource;
use dotfiles_dsc_termux_package::{QUERY_FORMAT, installed, missing};
use serde::{Deserialize, Serialize};
use std::process::{Command, ExitCode, Output};

/// One instance of the resource, as dsc passes it and as it's reported back.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Instance {
    packages: Vec<String>,
    /// Reported, never asked for: the packages not installed, so a set that
    /// installs them shows as a change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    missing: Option<Vec<String>>,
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

impl Instance {
    /// The packages of this instance that aren't installed. `dpkg-query`
    /// exits nonzero when it knows none of a name, but still reports the
    /// rest, so only a failure to run it is an error.
    fn missing(&self) -> Result<Vec<String>, String> {
        let output = run(
            Command::new("dpkg-query")
                .arg("-W")
                .arg(format!("-f={QUERY_FORMAT}"))
                .args(&self.packages),
            "dpkg-query",
        )?;
        let installed = installed(&String::from_utf8_lossy(&output.stdout));
        Ok(missing(&self.packages, &installed))
    }

    /// This instance as installed now.
    fn actual(&self) -> Result<Instance, String> {
        let missing = self.missing()?;
        Ok(Instance {
            packages: self.packages.clone(),
            in_desired_state: Some(missing.is_empty()),
            missing: Some(missing),
        })
    }
}

/// The resource: a list of Termux packages installed, as `Instance`
/// describes.
struct Package;

impl Resource for Package {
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
        let missing = instance.missing()?;
        if !missing.is_empty() {
            let output = run(
                Command::new("pkg").arg("install").arg("-y").args(&missing),
                "pkg",
            )?;
            if !output.status.success() {
                return Err(format!(
                    "pkg install {} failed: {}",
                    missing.join(" "),
                    String::from_utf8_lossy(&output.stderr).trim()
                ));
            }
        }
        let left = instance.missing()?;
        if left.is_empty() {
            Ok(Instance {
                packages: instance.packages.clone(),
                missing: Some(left),
                in_desired_state: None,
            })
        } else {
            Err(format!("pkg install left {} missing", left.join(" ")))
        }
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run("dsc-termux-package", &Package)
}
