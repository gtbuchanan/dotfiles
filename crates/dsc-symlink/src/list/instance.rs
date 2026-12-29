//! One instance of the `Dotfiles/SymlinkList` resource, as dsc passes it and
//! as it's reported back.

use super::Plan;
use dotfiles_dsc_resource::InDesiredState;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// One instance of the resource, as dsc passes it and as it's reported back.
#[derive(Debug, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schemars(title = "SymlinkList")]
pub struct Instance {
    /// The directory whose children are linked, as an absolute path.
    #[schemars(length(min = 1))]
    pub(crate) source: PathBuf,
    /// The directory of links, as an absolute path.
    #[schemars(length(min = 1))]
    pub(crate) path: PathBuf,
    /// A file a child must hold to be linked; absent, every child directory
    /// is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub(crate) marker: Option<String>,
    /// Children linked now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("readOnly" = true))]
    pub(crate) links: Option<Vec<String>>,
    /// Children with no link of their own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("readOnly" = true))]
    pub(crate) missing: Option<Vec<String>>,
    /// Links into the source whose child is gone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("readOnly" = true))]
    pub(crate) stale: Option<Vec<String>>,
    /// Children whose name a file, a directory or a link outside the source
    /// already holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("readOnly" = true))]
    pub(crate) blocked: Option<Vec<String>>,
    #[serde(
        rename = "_inDesiredState",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub(crate) in_desired_state: Option<InDesiredState>,
}

impl Instance {
    /// This instance as `plan` finds it, with `_inDesiredState` when
    /// `tested`.
    pub(crate) fn report(&self, plan: Plan, tested: bool) -> Self {
        Self {
            source: self.source.clone(),
            path: self.path.clone(),
            marker: self.marker.clone(),
            in_desired_state: tested.then_some(InDesiredState(plan.settled())),
            links: Some(plan.links),
            missing: Some(plan.missing),
            stale: Some(plan.stale),
            blocked: Some(plan.blocked),
        }
    }
}
