//! `dsc-symlink`: the `Dotfiles/Symlink` DSC resource, which owns one
//! symbolic link. dsc runs it per instance as `get`, `test` or `set`, passing
//! the instance as JSON; see dsc-symlink.dsc.resource.json beside this
//! crate's manifest.

use dotfiles_dsc_resource::Resource;
use dotfiles_dsc_symlink::{Found, in_desired_state, link};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::process::ExitCode;

/// One instance of the resource, as dsc passes it and as it's reported back.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Instance {
    path: PathBuf,
    target: PathBuf,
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
    /// What sits at this instance's path now, reported as an instance: the
    /// link's own target when it is one, the requested target otherwise.
    fn actual(&self, found: Found) -> Instance {
        let (exist, target) = match found {
            Found::Symlink(target) => (true, target),
            Found::Missing => (false, self.target.clone()),
            Found::Other => (true, self.target.clone()),
        };
        Instance {
            path: self.path.clone(),
            target,
            exist,
            in_desired_state: None,
        }
    }
}

/// The resource: one symbolic link, as `Instance` describes.
struct Symlink;

impl Resource for Symlink {
    type Instance = Instance;

    fn get(&self, instance: &Instance) -> Result<Instance, String> {
        Ok(instance.actual(link::find(&instance.path)?))
    }

    fn test(&self, instance: &Instance) -> Result<Instance, String> {
        let found = link::find(&instance.path)?;
        let desired = in_desired_state(instance.exist, &found, &instance.target);
        let mut state = instance.actual(found);
        state.in_desired_state = Some(desired);
        Ok(state)
    }

    fn set(&self, instance: &Instance) -> Result<Instance, String> {
        let found = link::find(&instance.path)?;
        if !in_desired_state(instance.exist, &found, &instance.target) {
            if instance.exist {
                link::create(&instance.path, &instance.target)?;
            } else {
                link::remove(&instance.path)?;
            }
        }
        self.get(instance)
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run("dsc-symlink", &Symlink)
}
