//! One instance of the `Dotfiles.Termux/Package` resource, as dsc passes it
//! and as it's reported back.

use dotfiles_dsc_resource::InDesiredState;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// One instance of the resource.
#[derive(Debug, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schemars(title = "Package")]
pub struct Instance {
    /// The packages to keep installed.
    #[schemars(length(min = 1), inner(length(min = 1)), extend("uniqueItems" = true))]
    pub(crate) packages: Vec<String>,
    /// The packages of the list not installed now, so a set that installs
    /// them shows as a change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("readOnly" = true))]
    pub(crate) missing: Option<Vec<String>>,
    #[serde(
        rename = "_inDesiredState",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub(crate) in_desired_state: Option<InDesiredState>,
}

impl Instance {
    /// This instance with `missing` the packages not installed now, and
    /// whether that is its desired state when known.
    pub(crate) fn actual(&self, missing: Vec<String>, in_desired_state: Option<bool>) -> Instance {
        Instance {
            packages: self.packages.clone(),
            missing: Some(missing),
            in_desired_state: in_desired_state.map(InDesiredState),
        }
    }
}
