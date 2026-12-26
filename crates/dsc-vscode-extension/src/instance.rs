//! One instance of the `Dotfiles/VSCodeExtension` resource, as dsc passes it
//! and as it's reported back.

use crate::Unsettled;
use serde::{Deserialize, Serialize};

/// One instance of the resource, as dsc passes it and as it's reported back.
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Instance {
    /// The extension IDs, each `publisher.name`.
    pub(crate) extensions: Vec<String>,
    /// Whether the extensions are kept installed or uninstalled. Reported
    /// false once none of an absent instance's extensions are installed.
    #[serde(
        rename = "_exist",
        default = "dotfiles_dsc_resource::default_true",
        skip_serializing_if = "dotfiles_dsc_resource::is_true"
    )]
    pub(crate) exist: bool,
    /// Reported, never asked for: the extensions not installed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) missing: Option<Vec<String>>,
    /// Reported, never asked for: the absent extensions installed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) present: Option<Vec<String>>,
    #[serde(
        rename = "_inDesiredState",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub(crate) in_desired_state: Option<bool>,
}

impl Instance {
    /// This instance as VS Code holds it now, given how far it is from
    /// settled.
    pub(crate) fn report(&self, unsettled: &Unsettled, in_desired_state: Option<bool>) -> Self {
        let (missing, present) = match unsettled {
            Unsettled::Missing(ids) => (Some(ids.clone()), None),
            Unsettled::Present(ids) => (None, Some(ids.clone())),
        };
        Self {
            extensions: self.extensions.clone(),
            exist: unsettled.exist(),
            missing,
            present,
            in_desired_state,
        }
    }
}
