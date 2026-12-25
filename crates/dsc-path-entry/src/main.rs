//! `dsc-path-entry`: the `Dotfiles.Windows/PathEntry` DSC resource, which owns
//! one entry of a user or machine PATH-like variable. dsc runs it per instance
//! as `get`, `test` or `set`, passing the instance as JSON; see
//! dsc-path-entry.dsc.resource.json beside this crate's manifest.

use dotfiles_dsc_path_entry::{Desired, applied, in_desired_state, in_order, present};
use dotfiles_dsc_resource::Resource;
use dotfiles_win_env::{self as variable, Scope};
use serde::{Deserialize, Serialize};
use std::process::ExitCode;

fn path() -> String {
    "Path".to_owned()
}

/// One instance of the resource, as dsc passes it and as it's reported back.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Instance {
    #[serde(default)]
    scope: Scope,
    #[serde(default = "path")]
    variable: String,
    entry: String,
    /// The entries this one must precede, each when both are present.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    before: Vec<String>,
    #[serde(rename = "_exist", default = "dotfiles_dsc_resource::default_true")]
    exist: bool,
    /// Reported, never asked for: whether the entry precedes its anchor, so a
    /// set that only moves the entry still shows as a change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    in_order: Option<bool>,
    #[serde(
        rename = "_inDesiredState",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    in_desired_state: Option<bool>,
}

impl Instance {
    fn desired(&self) -> Desired<'_> {
        Desired {
            entry: &self.entry,
            before: &self.before,
            exist: self.exist,
        }
    }
}

/// What `instance`'s variable holds now, reported as an instance.
fn actual(instance: &Instance) -> Result<Instance, String> {
    let entries = variable::read(instance.scope, &instance.variable)?;
    Ok(Instance {
        scope: instance.scope,
        variable: instance.variable.clone(),
        entry: instance.entry.clone(),
        before: instance.before.clone(),
        exist: present(&entries, &instance.entry, variable::expand),
        in_order: Some(in_order(
            &entries,
            &instance.entry,
            &instance.before,
            variable::expand,
        )),
        in_desired_state: None,
    })
}

/// The resource: one entry of a PATH-like variable, as `Instance` describes.
struct PathEntry;

impl Resource for PathEntry {
    type Instance = Instance;

    fn get(&self, instance: &Instance) -> Result<Instance, String> {
        actual(instance)
    }

    fn test(&self, instance: &Instance) -> Result<Instance, String> {
        let mut state = actual(instance)?;
        let entries = variable::read(instance.scope, &instance.variable)?;
        state.in_desired_state = Some(in_desired_state(
            &entries,
            &instance.desired(),
            variable::expand,
        ));
        Ok(state)
    }

    fn set(&self, instance: &Instance) -> Result<Instance, String> {
        let entries = variable::read(instance.scope, &instance.variable)?;
        if !in_desired_state(&entries, &instance.desired(), variable::expand) {
            let entries = applied(&entries, &instance.desired(), variable::expand);
            variable::write(instance.scope, &instance.variable, &entries)?;
        }
        actual(instance)
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run("dsc-path-entry", &PathEntry)
}
