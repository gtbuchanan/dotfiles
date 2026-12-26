//! One instance of the `Dotfiles.Termux/Package` resource, as dsc passes it
//! and as it's reported back.

use serde::{Deserialize, Serialize};

/// One instance of the resource.
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Instance {
    pub(crate) packages: Vec<String>,
    /// Reported, never asked for: the packages not installed, so a set that
    /// installs them shows as a change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) missing: Option<Vec<String>>,
    #[serde(
        rename = "_inDesiredState",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub(crate) in_desired_state: Option<bool>,
}

impl Instance {
    /// This instance with `missing` the packages not installed now, and
    /// whether that is its desired state when known.
    pub(crate) fn actual(&self, missing: Vec<String>, in_desired_state: Option<bool>) -> Instance {
        Instance {
            packages: self.packages.clone(),
            missing: Some(missing),
            in_desired_state,
        }
    }
}
