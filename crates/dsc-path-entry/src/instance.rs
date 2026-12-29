//! One instance of the `Dotfiles.Windows/PathEntry` resource, as dsc passes
//! it and as it's reported back.

use crate::Desired;
use dotfiles_dsc_resource::{Exist, InDesiredState};
use dotfiles_win_env::Scope;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

fn path() -> String {
    "Path".to_owned()
}

/// One instance of the resource, as dsc passes it and as it's reported back.
#[derive(Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schemars(title = "PATH entry")]
pub struct Instance {
    /// Whose variable: the user's, or the machine's.
    #[serde(default)]
    pub(crate) scope: Scope,
    /// The variable the entry belongs to.
    #[serde(default = "path")]
    pub(crate) variable: String,
    /// The entry, written as given. %NAME% expands when entries are compared.
    #[schemars(length(min = 1))]
    pub(crate) entry: String,
    /// The entries this one must precede, each when both are present.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(inner(length(min = 1)))]
    pub(crate) before: Vec<String>,
    #[serde(rename = "_exist", default)]
    pub(crate) exist: Exist,
    /// Whether the entry precedes its anchor, or has none to precede, so a set
    /// that only moves the entry still shows as a change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("readOnly" = true))]
    pub(crate) in_order: Option<bool>,
    #[serde(
        rename = "_inDesiredState",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub(crate) in_desired_state: Option<InDesiredState>,
}

impl Instance {
    /// What this instance asks of its variable.
    pub(crate) fn desired(&self) -> Desired<'_> {
        Desired {
            entry: &self.entry,
            before: &self.before,
            exist: self.exist.0,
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
