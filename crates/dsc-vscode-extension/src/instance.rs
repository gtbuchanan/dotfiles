//! One instance of the `Dotfiles/VSCodeExtension` resource, as dsc passes it
//! and as it's reported back.

use crate::Unsettled;
use dotfiles_dsc_resource::{Exist, InDesiredState};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// One instance of the resource, as dsc passes it and as it's reported back.
#[derive(Debug, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schemars(title = "VSCodeExtension")]
pub struct Instance {
    /// The extension IDs, each publisher.name, to keep installed, or where
    /// _exist is false, uninstalled.
    #[schemars(length(min = 1), inner(length(min = 1)), extend("uniqueItems" = true))]
    pub(crate) extensions: Vec<String>,
    /// Whether the extensions are kept installed or uninstalled. Reported
    /// false once none of an absent instance's extensions are installed.
    #[serde(rename = "_exist", default, skip_serializing_if = "Exist::is_true")]
    pub(crate) exist: Exist,
    /// The extensions of the list not installed now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("readOnly" = true))]
    pub(crate) missing: Option<Vec<String>>,
    /// Where _exist is false, the extensions of the list installed now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("readOnly" = true))]
    pub(crate) present: Option<Vec<String>>,
    #[serde(
        rename = "_inDesiredState",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub(crate) in_desired_state: Option<InDesiredState>,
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
            exist: Exist(unsettled.exist()),
            missing,
            present,
            in_desired_state: in_desired_state.map(InDesiredState),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::Unsettled;
    use crate::fixtures::{instance, reported};
    use serde_json::json;

    fn ids(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|&id| id.to_owned()).collect()
    }

    #[test]
    fn reports_the_missing_extensions() {
        let declared = instance(json!({"extensions": ["a.a", "b.b"]}));
        assert_eq!(
            reported(&declared.report(&Unsettled::Missing(ids(&["b.b"])), Some(false))),
            json!({"extensions": ["a.a", "b.b"], "missing": ["b.b"], "_inDesiredState": false})
        );
    }

    #[test]
    fn reports_the_absent_extensions_still_installed() {
        let declared = instance(json!({"extensions": ["a.a"], "_exist": false}));
        assert_eq!(
            reported(&declared.report(&Unsettled::Present(ids(&["a.a"])), None)),
            json!({"extensions": ["a.a"], "present": ["a.a"]})
        );
    }

    #[test]
    fn reports_an_absent_list_none_of_which_is_installed_as_not_existing() {
        let declared = instance(json!({"extensions": ["a.a"], "_exist": false}));
        assert_eq!(
            reported(&declared.report(&Unsettled::Present(Vec::new()), None)),
            json!({"extensions": ["a.a"], "present": [], "_exist": false})
        );
    }
}
