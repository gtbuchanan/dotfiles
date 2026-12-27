//! One instance of the `Dotfiles/FilePurge` resource, as dsc passes it and as
//! it's reported back.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// One instance of the resource, as dsc passes it and as it's reported back.
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Instance {
    pub(crate) directory: PathBuf,
    pub(crate) extension: String,
    /// The matching files found, reported and never read.
    #[serde(default, skip_deserializing)]
    pub(crate) files: Vec<String>,
    #[serde(
        rename = "_inDesiredState",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub(crate) in_desired_state: Option<bool>,
}

impl Instance {
    /// The directory, holding `files` that match, reported as an instance.
    pub(crate) fn report(&self, files: Vec<String>, in_desired_state: Option<bool>) -> Self {
        Self {
            directory: self.directory.clone(),
            extension: self.extension.clone(),
            files,
            in_desired_state,
        }
    }
}
