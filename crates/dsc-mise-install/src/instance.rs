//! One instance of the `Dotfiles/MiseInstall` resource, as dsc passes it and
//! as it's reported back.

use serde::{Deserialize, Serialize};

/// One instance of the resource, as dsc passes it and as it's reported back.
/// It has nothing to ask for: the pins are the global mise config's.
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Instance {
    /// Reported, never asked for: each pinned tool not installed, as
    /// `tool@version`, so a set that installs one shows as a change.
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
    /// The state to report: the pinned tools not installed, and with
    /// `tested`, whether that is none.
    pub(crate) fn report(missing: Vec<String>, tested: bool) -> Self {
        Self {
            in_desired_state: tested.then_some(missing.is_empty()),
            missing: Some(missing),
        }
    }
}
