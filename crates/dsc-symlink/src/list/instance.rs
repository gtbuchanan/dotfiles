//! One instance of the `Dotfiles/SymlinkList` resource, as dsc passes it and
//! as it's reported back.

use super::Plan;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// One instance of the resource, as dsc passes it and as it's reported back.
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Instance {
    pub(crate) source: PathBuf,
    pub(crate) path: PathBuf,
    /// A file a child of `source` must hold to be linked; absent, every
    /// child directory is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) marker: Option<String>,
    /// Reported, never asked for: the children linked now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) links: Option<Vec<String>>,
    /// Reported: children with no link of their own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) missing: Option<Vec<String>>,
    /// Reported: owned links whose child is gone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) stale: Option<Vec<String>>,
    /// Reported: children whose name something unowned holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) blocked: Option<Vec<String>>,
    #[serde(
        rename = "_inDesiredState",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub(crate) in_desired_state: Option<bool>,
}

impl Instance {
    /// This instance as `plan` finds it, with `_inDesiredState` when
    /// `tested`.
    pub(crate) fn report(&self, plan: Plan, tested: bool) -> Self {
        Self {
            source: self.source.clone(),
            path: self.path.clone(),
            marker: self.marker.clone(),
            in_desired_state: tested.then_some(plan.settled()),
            links: Some(plan.links),
            missing: Some(plan.missing),
            stale: Some(plan.stale),
            blocked: Some(plan.blocked),
        }
    }
}
