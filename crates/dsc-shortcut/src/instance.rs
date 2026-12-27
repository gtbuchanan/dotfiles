//! One instance of the `Dotfiles.Windows/Shortcut` resource, as dsc passes it
//! and as it's reported back.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// One instance of the resource, as dsc passes it and as it's reported back.
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Instance {
    pub(crate) path: PathBuf,
    pub(crate) target: String,
    #[serde(rename = "_exist", default = "dotfiles_dsc_resource::default_true")]
    pub(crate) exist: bool,
    #[serde(
        rename = "_inDesiredState",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub(crate) in_desired_state: Option<bool>,
}

impl Instance {
    /// The link at this instance's path, whose target is `actual` or which
    /// is missing when that's none, reported as an instance: its own target
    /// when it exists, the requested one when it doesn't.
    pub(crate) fn report(&self, actual: Option<String>, in_desired_state: Option<bool>) -> Self {
        Self {
            path: self.path.clone(),
            exist: actual.is_some(),
            target: actual.unwrap_or_else(|| self.target.clone()),
            in_desired_state,
        }
    }
}
