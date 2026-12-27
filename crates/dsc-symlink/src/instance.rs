//! One instance of the `Dotfiles/Symlink` resource, as dsc passes it and as
//! it's reported back.

use crate::Found;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// One instance of the resource, as dsc passes it and as it's reported back.
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Instance {
    pub(crate) path: PathBuf,
    pub(crate) target: PathBuf,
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
    /// What sits at this instance's path now, `found`, reported as an
    /// instance: the link's own target when it is one, the requested target
    /// otherwise.
    pub(crate) fn report(&self, found: Found, in_desired_state: Option<bool>) -> Self {
        let (exist, target) = match found {
            Found::Symlink(target) => (true, target),
            Found::Missing => (false, self.target.clone()),
            Found::Other => (true, self.target.clone()),
        };
        Self {
            path: self.path.clone(),
            target,
            exist,
            in_desired_state,
        }
    }
}
