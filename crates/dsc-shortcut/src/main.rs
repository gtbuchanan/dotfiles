//! `dsc-shortcut`: the `Dotfiles.Windows/Shortcut` DSC resource, which owns
//! one shell link (`.lnk`) file. dsc runs it per instance as `get`, `test` or
//! `set`, passing the instance as JSON; see dsc-shortcut.dsc.resource.json
//! beside this crate's manifest.

use dotfiles_dsc_resource::Resource;
use dotfiles_dsc_shortcut::{in_desired_state, link};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

/// One instance of the resource, as dsc passes it and as it's reported back.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Instance {
    path: PathBuf,
    target: String,
    #[serde(rename = "_exist", default = "dotfiles_dsc_resource::default_true")]
    exist: bool,
    #[serde(
        rename = "_inDesiredState",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    in_desired_state: Option<bool>,
}

impl Instance {
    /// The link at this instance's path now, reported as an instance: its
    /// own target when it exists, the requested one when it doesn't.
    fn actual(&self) -> Result<Instance, String> {
        let target = link::target(&self.path)?;
        Ok(Instance {
            path: self.path.clone(),
            exist: target.is_some(),
            target: target.unwrap_or_else(|| self.target.clone()),
            in_desired_state: None,
        })
    }

    fn in_desired_state(&self) -> Result<bool, String> {
        let actual = link::target(&self.path)?;
        Ok(in_desired_state(
            self.exist,
            actual.as_deref(),
            &self.target,
        ))
    }
}

/// The resource: one shell link, as `Instance` describes.
struct Shortcut;

impl Resource for Shortcut {
    type Instance = Instance;

    fn get(&self, instance: &Instance) -> Result<Instance, String> {
        instance.actual()
    }

    fn test(&self, instance: &Instance) -> Result<Instance, String> {
        let mut state = instance.actual()?;
        state.in_desired_state = Some(instance.in_desired_state()?);
        Ok(state)
    }

    fn set(&self, instance: &Instance) -> Result<Instance, String> {
        if !instance.in_desired_state()? {
            if instance.exist {
                if let Some(parent) = instance.path.parent() {
                    fs::create_dir_all(parent).map_err(|error| {
                        format!("couldn't create {}: {error}", parent.display())
                    })?;
                }
                link::write(&instance.path, &instance.target)?;
            } else {
                fs::remove_file(&instance.path).map_err(|error| {
                    format!("couldn't remove {}: {error}", instance.path.display())
                })?;
            }
        }
        instance.actual()
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run("dsc-shortcut", &Shortcut)
}
