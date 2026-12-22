//! `dsc-file-purge`: the `Dotfiles/FilePurge` DSC resource, which keeps one
//! directory free of files with one extension. dsc runs it per instance as
//! `get`, `test` or `set`, passing the instance as JSON; see
//! dsc-file-purge.dsc.resource.json beside this crate's manifest.

use dotfiles_dsc_file_purge::{matching, purge};
use dotfiles_dsc_resource::Resource;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::process::ExitCode;

/// One instance of the resource, as dsc passes it and as it's reported back.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Instance {
    directory: PathBuf,
    extension: String,
    /// The matching files found, reported and never read.
    #[serde(default, skip_deserializing)]
    files: Vec<String>,
    #[serde(
        rename = "_inDesiredState",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    in_desired_state: Option<bool>,
}

impl Instance {
    /// The directory now, reported as an instance listing what it matches.
    fn actual(&self) -> Result<Instance, String> {
        Ok(Instance {
            directory: self.directory.clone(),
            extension: self.extension.clone(),
            files: matching(&self.directory, &self.extension)?,
            in_desired_state: None,
        })
    }
}

/// The resource: one directory and extension, as `Instance` describes.
struct FilePurge;

impl Resource for FilePurge {
    type Instance = Instance;

    fn get(&self, instance: &Instance) -> Result<Instance, String> {
        instance.actual()
    }

    fn test(&self, instance: &Instance) -> Result<Instance, String> {
        let mut state = instance.actual()?;
        state.in_desired_state = Some(state.files.is_empty());
        Ok(state)
    }

    /// Refused files stay, reported as warnings: failing would fail every
    /// apply until someone fixed the permissions.
    fn set(&self, instance: &Instance) -> Result<Instance, String> {
        for name in purge(&instance.directory, &instance.extension)? {
            dotfiles_dsc_resource::warn(&format!(
                "not allowed to delete {}",
                instance.directory.join(name).display()
            ));
        }
        instance.actual()
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run("dsc-file-purge", &FilePurge)
}
