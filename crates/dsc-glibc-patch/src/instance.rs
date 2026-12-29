//! One instance of the `Dotfiles.Termux/GlibcPatch` resource, as dsc passes
//! it and as it's reported back.

use dotfiles_dsc_resource::InDesiredState;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// One instance of the resource.
#[derive(Debug, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schemars(title = "GlibcPatch")]
pub struct Instance {
    /// The binary to patch.
    #[schemars(length(min = 1))]
    pub(crate) path: PathBuf,
    /// The interpreter the binary names now, so a set that patches it shows
    /// as a change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("readOnly" = true))]
    pub(crate) interpreter: Option<String>,
    #[serde(
        rename = "_inDesiredState",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub(crate) in_desired_state: Option<InDesiredState>,
}

impl Instance {
    /// This instance with the binary naming `interpreter`, and whether that
    /// is its desired state when known.
    pub(crate) fn actual(&self, interpreter: String, in_desired_state: Option<bool>) -> Instance {
        Instance {
            path: self.path.clone(),
            interpreter: Some(interpreter),
            in_desired_state: in_desired_state.map(InDesiredState),
        }
    }
}
