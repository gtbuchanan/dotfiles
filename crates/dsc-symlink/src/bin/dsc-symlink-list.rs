//! `dsc-symlink-list`: the `Dotfiles/SymlinkList` DSC resource, which keeps a
//! directory holding one link per qualifying child of a source directory.
//! dsc runs it per instance as `get`, `test` or `set`, passing the instance as
//! JSON; see dsc-symlink-list.dsc.resource.json beside this crate's manifest.

use dotfiles_dsc_resource::Resource;
use dotfiles_dsc_symlink::link;
use dotfiles_dsc_symlink::list::{Plan, plan};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// One instance of the resource, as dsc passes it and as it's reported back.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Instance {
    source: PathBuf,
    path: PathBuf,
    /// A file a child of `source` must hold to be linked; absent, every
    /// child directory is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    marker: Option<String>,
    /// Reported, never asked for: the children linked now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    links: Option<Vec<String>>,
    /// Reported: children with no link of their own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    missing: Option<Vec<String>>,
    /// Reported: owned links whose child is gone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    stale: Option<Vec<String>>,
    /// Reported: children whose name something unowned holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    blocked: Option<Vec<String>>,
    #[serde(
        rename = "_inDesiredState",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    in_desired_state: Option<bool>,
}

/// The names of the entries of `dir`, or none when it doesn't exist.
fn entry_names(dir: &Path) -> Result<Vec<String>, String> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(format!("couldn't read {}: {error}", dir.display())),
    };
    entries
        .map(|entry| {
            entry
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .map_err(|error| format!("couldn't read {}: {error}", dir.display()))
        })
        .collect()
}

impl Instance {
    /// The children of `source` to link: its directories, holding `marker`
    /// where one is given.
    fn children(&self) -> Result<Vec<String>, String> {
        Ok(entry_names(&self.source)?
            .into_iter()
            .filter(|name| {
                let dir = self.source.join(name);
                dir.is_dir()
                    && self
                        .marker
                        .as_ref()
                        .is_none_or(|marker| dir.join(marker).is_file())
            })
            .collect())
    }

    /// What the directory of links needs now.
    fn plan(&self) -> Result<Plan, String> {
        let entries = entry_names(&self.path)?
            .into_iter()
            .map(|name| link::find(&self.path.join(&name)).map(|found| (name, found)))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(plan(&self.source, &self.children()?, &entries))
    }

    /// This instance as `plan` finds it, with `_inDesiredState` when
    /// `tested`. A blocked name is beyond the resource, so it doesn't hold
    /// the directory out of its desired state.
    fn state(&self, plan: Plan, tested: bool) -> Instance {
        Instance {
            source: self.source.clone(),
            path: self.path.clone(),
            marker: self.marker.clone(),
            in_desired_state: tested.then_some(plan.missing.is_empty() && plan.stale.is_empty()),
            links: Some(plan.links),
            missing: Some(plan.missing),
            stale: Some(plan.stale),
            blocked: Some(plan.blocked),
        }
    }
}

/// The resource: a directory of links into a source, as `Instance`
/// describes.
struct SymlinkList;

impl Resource for SymlinkList {
    type Instance = Instance;

    fn get(&self, instance: &Instance) -> Result<Instance, String> {
        Ok(instance.state(instance.plan()?, false))
    }

    fn test(&self, instance: &Instance) -> Result<Instance, String> {
        Ok(instance.state(instance.plan()?, true))
    }

    fn set(&self, instance: &Instance) -> Result<Instance, String> {
        let needed = instance.plan()?;
        for name in &needed.missing {
            link::create(&instance.path.join(name), &instance.source.join(name))?;
        }
        for name in &needed.stale {
            link::remove(&instance.path.join(name))?;
        }
        for name in &needed.blocked {
            dotfiles_dsc_resource::warn(&format!(
                "left {} alone: it isn't a link into {}",
                instance.path.join(name).display(),
                instance.source.display()
            ));
        }
        Ok(instance.state(instance.plan()?, false))
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run("dsc-symlink-list", &SymlinkList)
}
