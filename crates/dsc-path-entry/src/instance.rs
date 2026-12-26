//! One instance of the `Dotfiles.Windows/PathEntry` resource, as dsc passes
//! it and as it's reported back.

use crate::Desired;
use dotfiles_win_env::Scope;
use serde::{Deserialize, Serialize};

fn path() -> String {
    "Path".to_owned()
}

/// One instance of the resource, as dsc passes it and as it's reported back.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Instance {
    #[serde(default)]
    pub(crate) scope: Scope,
    #[serde(default = "path")]
    pub(crate) variable: String,
    pub(crate) entry: String,
    /// The entries this one must precede, each when both are present.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) before: Vec<String>,
    #[serde(rename = "_exist", default = "dotfiles_dsc_resource::default_true")]
    pub(crate) exist: bool,
    /// Reported, never asked for: whether the entry precedes its anchor, so a
    /// set that only moves the entry still shows as a change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) in_order: Option<bool>,
    #[serde(
        rename = "_inDesiredState",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub(crate) in_desired_state: Option<bool>,
}

impl Instance {
    /// What this instance asks of its variable.
    pub(crate) fn desired(&self) -> Desired<'_> {
        Desired {
            entry: &self.entry,
            before: &self.before,
            exist: self.exist,
        }
    }
}

/// Instances the other modules' tests build.
#[cfg(test)]
pub(crate) mod fixtures {
    use super::Instance;
    use serde_json::{Value, json};

    /// An instance owning `C:\wrappers` in the user's Path, with `extra`
    /// properties.
    pub(crate) fn instance(extra: &Value) -> Instance {
        let mut instance = json!({"entry": r"C:\wrappers"});
        if let (Some(instance), Some(extra)) = (instance.as_object_mut(), extra.as_object()) {
            instance.extend(extra.clone());
        }
        serde_json::from_value(instance).expect("an instance")
    }
}
