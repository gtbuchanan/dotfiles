//! `dsc-app-alias`: the `Dotfiles.Windows/AppExecutionAlias` DSC resource,
//! which removes an app execution alias. dsc runs it per instance as `get`,
//! `test` or `set`, passing the instance as JSON; see
//! dsc-app-alias.dsc.resource.json beside this crate's manifest.

use dotfiles_dsc_app_alias::{Found, Step, alias, alias_path, in_desired_state, step};
use dotfiles_dsc_resource::Resource;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// One instance of the resource, as dsc passes it and as it's reported back.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Instance {
    /// The alias's file name, such as `wt.exe`.
    name: String,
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
    /// Where this instance's alias sits.
    fn path(&self) -> Result<PathBuf, String> {
        let local_app_data = std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA isn't set")?;
        alias_path(Path::new(&local_app_data), &self.name)
    }

    /// This instance reported as one that exists only where an alias does.
    fn report(&self, found: Found, in_desired_state: Option<bool>) -> Instance {
        Instance {
            name: self.name.clone(),
            exist: found == Found::Alias,
            in_desired_state,
        }
    }
}

/// The resource: one app execution alias, as `Instance` describes.
struct AppExecutionAlias;

impl Resource for AppExecutionAlias {
    type Instance = Instance;

    fn get(&self, instance: &Instance) -> Result<Instance, String> {
        Ok(instance.report(alias::find(&instance.path()?)?, None))
    }

    fn test(&self, instance: &Instance) -> Result<Instance, String> {
        let found = alias::find(&instance.path()?)?;
        Ok(instance.report(found, Some(in_desired_state(instance.exist, found))))
    }

    fn set(&self, instance: &Instance) -> Result<Instance, String> {
        let path = instance.path()?;
        let found = alias::find(&path)?;
        let after = match step(instance.exist, found)? {
            Step::Leave => found,
            Step::Remove => {
                /* Deleting a reparse point removes it, not what it points at. */
                fs::remove_file(&path)
                    .map_err(|error| format!("couldn't remove {}: {error}", path.display()))?;
                Found::Missing
            }
        };
        Ok(instance.report(after, None))
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run("dsc-app-alias", &AppExecutionAlias)
}
