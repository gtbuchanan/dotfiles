//! `dsc-vs-components`: the `Dotfiles.Windows/VSComponents` DSC resource,
//! which keeps a list of components installed in one Visual Studio
//! installation, or uninstalled. dsc runs it per instance as `get`, `test`
//! or `set`, passing the instance as JSON; see
//! dsc-vs-components.dsc.resource.json beside this crate's manifest.

use dotfiles_dsc_resource::Resource;
use dotfiles_dsc_vs_components::{
    Modified, NoInstallation, Unsettled, installation, installations, modified, modify_args,
    unsettled,
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::process::{Command, ExitCode};

/// One instance of the resource, as dsc passes it and as it's reported back.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Instance {
    /// The installation's product, such as
    /// `Microsoft.VisualStudio.Product.Community`.
    product_id: String,
    /// The channel it installs from, such as `VisualStudio.18.Release`.
    channel_id: String,
    /// The component IDs to keep installed, or uninstalled.
    components: Vec<String>,
    /// Whether the components are kept installed or uninstalled. Reported
    /// false once none of an absent instance's components are installed.
    #[serde(
        rename = "_exist",
        default = "dotfiles_dsc_resource::default_true",
        skip_serializing_if = "dotfiles_dsc_resource::is_true"
    )]
    exist: bool,
    /// Reported, never asked for: the components not installed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    missing: Option<Vec<String>>,
    /// Reported, never asked for: the absent components installed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    present: Option<Vec<String>>,
    #[serde(
        rename = "_inDesiredState",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    in_desired_state: Option<bool>,
}

/// The installer's directory, which holds both `vswhere.exe` and
/// `setup.exe` wherever Visual Studio is installed.
fn installer_dir() -> Result<PathBuf, String> {
    let program_files =
        std::env::var_os("ProgramFiles(x86)").ok_or("ProgramFiles(x86) isn't set")?;
    Ok(PathBuf::from(program_files)
        .join("Microsoft Visual Studio")
        .join("Installer"))
}

/// Runs `program` from the installer's directory with `args`, keeping its
/// output off this process's stdout, which dsc reads as the result. The
/// name takes the platform's executable suffix, so the tests' stubs serve
/// off Windows too.
fn run(program: &str, args: &[String]) -> Result<std::process::Output, String> {
    let executable = format!("{program}{}", std::env::consts::EXE_SUFFIX);
    Command::new(installer_dir()?.join(executable))
        .args(args)
        .output()
        .map_err(|error| format!("couldn't run {program}: {error}"))
}

/// What `observe` found: the matching installation's directory, `None`
/// where none matches, and the components it doesn't hold as asked.
struct Observed {
    path: Option<String>,
    unsettled: Unsettled,
}

impl Instance {
    /// The installation's state against this instance.
    fn observe(&self) -> Result<Observed, String> {
        let args = [
            "-all",
            "-prerelease",
            "-products",
            "*",
            "-include",
            "packages",
            "-format",
            "json",
            "-utf8",
        ]
        .map(str::to_owned);
        let output = run("vswhere", &args)?;
        if !output.status.success() {
            return Err(format!(
                "vswhere failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
        let all = installations(&String::from_utf8_lossy(&output.stdout))?;
        let found = installation(&all, &self.product_id, &self.channel_id)?;
        Ok(Observed {
            path: found.map(|found| found.path.clone()),
            unsettled: unsettled(
                &self.components,
                self.exist,
                found.map(|found| &found.packages),
            )
            .map_err(|NoInstallation| {
                format!(
                    "{} isn't installed from {}",
                    self.product_id, self.channel_id
                )
            })?,
        })
    }

    /// This instance as the installation holds it now, given what
    /// `observe` found.
    fn report(&self, unsettled: &Unsettled, in_desired_state: Option<bool>) -> Instance {
        let (missing, present) = match unsettled {
            Unsettled::Missing(ids) => (Some(ids.clone()), None),
            Unsettled::Present(ids) => (None, Some(ids.clone())),
        };
        Instance {
            product_id: self.product_id.clone(),
            channel_id: self.channel_id.clone(),
            components: self.components.clone(),
            exist: unsettled.exist(),
            missing,
            present,
            in_desired_state,
        }
    }
}

/// The resource: components kept installed or uninstalled in one Visual
/// Studio installation, as `Instance` describes.
struct VSComponents;

impl Resource for VSComponents {
    type Instance = Instance;

    fn get(&self, instance: &Instance) -> Result<Instance, String> {
        Ok(instance.report(&instance.observe()?.unsettled, None))
    }

    fn test(&self, instance: &Instance) -> Result<Instance, String> {
        let unsettled = instance.observe()?.unsettled;
        Ok(instance.report(&unsettled, Some(unsettled.is_settled())))
    }

    fn set(&self, instance: &Instance) -> Result<Instance, String> {
        let before = instance.observe()?;
        if before.unsettled.is_settled() {
            return Ok(instance.report(&before.unsettled, None));
        }
        /* Unsettled components mean `observe` found the installation. */
        let path = before.path.ok_or("no installation matches")?;
        let output = run("setup", &modify_args(&path, &before.unsettled))?;
        let ended = modified(
            output.status.code(),
            &String::from_utf8_lossy(&output.stdout),
            &String::from_utf8_lossy(&output.stderr),
        )?;
        if ended == Modified::RebootRequired {
            dotfiles_dsc_resource::warn(
                "the Visual Studio installer changed the components; the change takes effect after a restart",
            );
        }
        let after = instance.observe()?.unsettled;
        if !after.is_settled() {
            let state = match after {
                Unsettled::Missing(_) => "uninstalled",
                Unsettled::Present(_) => "installed",
            };
            return Err(format!(
                "the Visual Studio installer left {} {state}",
                after.ids().join(" ")
            ));
        }
        Ok(instance.report(&after, None))
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run("dsc-vs-components", &VSComponents)
}
