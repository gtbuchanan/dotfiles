//! One instance of the `Dotfiles/Symlink` resource, as dsc passes it and as
//! it's reported back.

use crate::Found;
use dotfiles_dsc_resource::{Exist, InDesiredState};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// One instance of the resource, as dsc passes it and as it's reported back.
#[derive(Debug, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schemars(title = "Symlink")]
pub struct Instance {
    /// The link. set creates its directory.
    #[schemars(length(min = 1))]
    pub(crate) path: PathBuf,
    /// What the link points to, stored as given.
    #[schemars(length(min = 1))]
    pub(crate) target: PathBuf,
    /// Whether the link should exist. False removes a link at the path and
    /// leaves anything that isn't one.
    #[serde(rename = "_exist", default)]
    pub(crate) exist: Exist,
    #[serde(
        rename = "_inDesiredState",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub(crate) in_desired_state: Option<InDesiredState>,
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
            exist: Exist(exist),
            in_desired_state: in_desired_state.map(InDesiredState),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::Found;
    use crate::fixtures::{TARGET, instance, reported};
    use serde_json::json;
    use std::path::PathBuf;

    #[test]
    fn reports_a_link_with_its_own_target() {
        assert_eq!(
            reported(&instance(true).report(Found::Symlink(PathBuf::from("/old")), Some(false))),
            json!({
                "path": "/home/user/agent.sh",
                "target": "/old",
                "_exist": true,
                "_inDesiredState": false,
            })
        );
    }

    #[test]
    fn reports_a_missing_link_as_not_existing() {
        assert_eq!(
            reported(&instance(true).report(Found::Missing, None)),
            json!({"path": "/home/user/agent.sh", "target": TARGET, "_exist": false})
        );
    }

    #[test]
    fn reports_a_file_in_the_way_as_existing() {
        assert_eq!(
            reported(&instance(false).report(Found::Other, None))["_exist"],
            json!(true)
        );
    }
}
