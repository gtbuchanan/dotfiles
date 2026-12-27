//! One instance of the `Dotfiles/WinGetPackage` resource, as dsc passes it
//! and as it's reported back.

use crate::{Package, Unsettled, WINGET, ids};
use serde::{Deserialize, Serialize};

/// One instance of the resource, as dsc passes it and as it's reported back.
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Instance {
    /// The package IDs, as winget names them in `source`.
    pub(crate) packages: Vec<Package>,
    /// The source the packages come from.
    #[serde(default = "winget_source")]
    pub(crate) source: String,
    /// Whether the packages are kept installed or uninstalled. Reported false
    /// once none of an absent instance's packages are installed.
    #[serde(
        rename = "_exist",
        default = "dotfiles_dsc_resource::default_true",
        skip_serializing_if = "dotfiles_dsc_resource::is_true"
    )]
    pub(crate) exist: bool,
    /// Reported, never asked for: the packages not installed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) missing: Option<Vec<String>>,
    /// Reported, never asked for: the absent packages installed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) present: Option<Vec<String>>,
    #[serde(
        rename = "_inDesiredState",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub(crate) in_desired_state: Option<bool>,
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
            exist: unsettled.exist(),
            missing,
            present,
            in_desired_state,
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
