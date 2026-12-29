//! One instance of the `Dotfiles.Windows/AppExecutionAlias` resource, as dsc
//! passes it and as it's reported back.

use crate::Found;
use dotfiles_dsc_resource::{Exist, InDesiredState};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// One instance of the resource, as dsc passes it and as it's reported back.
#[derive(Debug, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schemars(title = "AppExecutionAlias")]
pub struct Instance {
    /// The alias's file name, such as wt.exe. Windows keeps every alias in
    /// `Microsoft\WindowsApps` under `%LOCALAPPDATA%`.
    #[schemars(regex(pattern = r#"^[^\\/:*?<>"|\u0000-\u001f]+$"#))]
    pub(crate) name: String,
    #[serde(rename = "_exist", default, skip_serializing_if = "Exist::is_true")]
    pub(crate) exist: Exist,
    #[serde(
        rename = "_inDesiredState",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub(crate) in_desired_state: Option<InDesiredState>,
}

impl Instance {
    /// This instance reported as one that exists only where an alias does.
    pub(crate) fn report(&self, found: Found, in_desired_state: Option<bool>) -> Self {
        Self {
            name: self.name.clone(),
            exist: Exist(found == Found::Alias),
            in_desired_state: in_desired_state.map(InDesiredState),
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
