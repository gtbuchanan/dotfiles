//! One instance of the `Dotfiles/WinGetPackage` resource, as dsc passes it
//! and as it's reported back.

use crate::{Package, Unsettled, WINGET, ids};
use dotfiles_dsc_resource::{Exist, InDesiredState};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// One instance of the resource, as dsc passes it and as it's reported back.
#[derive(Debug, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schemars(title = "WinGetPackage")]
pub struct Instance {
    /// The packages, by ID as winget names them in source, to keep
    /// installed, or where _exist is false, uninstalled. A package to install
    /// at a pinned version when missing takes an object with its id and
    /// version.
    #[schemars(length(min = 1), extend("uniqueItems" = true))]
    pub(crate) packages: Vec<Package>,
    /// The winget source the packages come from, such as winget or msstore.
    #[serde(default = "winget_source")]
    #[schemars(length(min = 1))]
    pub(crate) source: String,
    /// Whether the packages are kept installed or uninstalled. Reported false
    /// once none of an absent instance's packages are installed.
    #[serde(rename = "_exist", default, skip_serializing_if = "Exist::is_true")]
    pub(crate) exist: Exist,
    /// The packages of the list not installed now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("readOnly" = true))]
    pub(crate) missing: Option<Vec<String>>,
    /// Where _exist is false, the packages of the list installed now.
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

fn winget_source() -> String {
    WINGET.to_owned()
}

impl Instance {
    /// This instance as winget holds it now, given how far it is from
    /// settled.
    pub(crate) fn report(&self, unsettled: &Unsettled, in_desired_state: Option<bool>) -> Self {
        let (missing, present) = match unsettled {
            Unsettled::Missing(_) => (Some(ids(unsettled)), None),
            Unsettled::Present(_) => (None, Some(ids(unsettled))),
        };
        Self {
            packages: self.packages.clone(),
            source: self.source.clone(),
            exist: Exist(unsettled.exist()),
            missing,
            present,
            in_desired_state: in_desired_state.map(InDesiredState),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::fixtures::{instance, reported};
    use crate::{Package, Unsettled};
    use serde_json::json;

    fn git() -> Vec<Package> {
        vec![Package::Id("Git.Git".to_owned())]
    }

    #[test]
    fn takes_the_winget_source_by_default() {
        assert_eq!(instance(json!({"packages": []})).source, "winget");
    }

    #[test]
    fn reports_the_missing_packages() {
        let declared = instance(json!({"packages": ["Git.Git"]}));
        assert_eq!(
            reported(&declared.report(&Unsettled::Missing(git()), Some(false))),
            json!({
                "packages": ["Git.Git"],
                "source": "winget",
                "missing": ["Git.Git"],
                "_inDesiredState": false,
            })
        );
    }

    #[test]
    fn reports_the_absent_packages_still_installed() {
        let declared = instance(json!({"packages": ["Git.Git"], "_exist": false}));
        assert_eq!(
            reported(&declared.report(&Unsettled::Present(git()), None)),
            json!({"packages": ["Git.Git"], "source": "winget", "present": ["Git.Git"]})
        );
    }

    #[test]
    fn reports_an_absent_list_none_of_which_is_installed_as_not_existing() {
        let declared = instance(json!({"packages": ["Git.Git"], "_exist": false}));
        assert_eq!(
            reported(&declared.report(&Unsettled::Present(Vec::new()), None))["_exist"],
            json!(false)
        );
    }
}
