//! One instance of the `Dotfiles.Windows/AppExecutionAlias` resource, as dsc
//! passes it and as it's reported back.

use crate::Found;
use serde::{Deserialize, Serialize};

/// One instance of the resource, as dsc passes it and as it's reported back.
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Instance {
    /// The alias's file name, such as `wt.exe`.
    pub(crate) name: String,
    #[serde(
        rename = "_exist",
        default = "dotfiles_dsc_resource::default_true",
        skip_serializing_if = "dotfiles_dsc_resource::is_true"
    )]
    pub(crate) exist: bool,
    #[serde(
        rename = "_inDesiredState",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub(crate) in_desired_state: Option<bool>,
}

impl Instance {
    /// This instance reported as one that exists only where an alias does.
    pub(crate) fn report(&self, found: Found, in_desired_state: Option<bool>) -> Self {
        Self {
            name: self.name.clone(),
            exist: found == Found::Alias,
            in_desired_state,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::Found;
    use crate::fixtures::{instance, reported};
    use serde_json::json;

    #[test]
    fn reports_an_alias_as_existing() {
        assert_eq!(
            reported(&instance(false).report(Found::Alias, Some(false))),
            json!({"name": "wt.exe", "_inDesiredState": false})
        );
    }

    #[test]
    fn reports_something_else_at_the_path_as_no_alias() {
        assert_eq!(
            reported(&instance(true).report(Found::Other, None)),
            json!({"name": "wt.exe", "_exist": false})
        );
    }
}
