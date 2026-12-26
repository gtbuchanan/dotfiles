//! One instance of the `Dotfiles/PnpmGlobal` resource, as dsc passes it and
//! as it's reported back.

use crate::Package;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// One instance of the resource, as dsc passes it and as it's reported back.
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Instance {
    /// Each with its version, or by name alone where `_exist` is false.
    pub(crate) packages: Vec<Package>,
    /// Whether the packages are kept installed or uninstalled. Reported
    /// false once none of an absent instance's packages are installed.
    #[serde(
        rename = "_exist",
        default = "dotfiles_dsc_resource::default_true",
        skip_serializing_if = "dotfiles_dsc_resource::is_true"
    )]
    pub(crate) exist: bool,
    /// The object pnpm keeps as `globalPackagesConfig`, set whole.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) config: Option<Value>,
    /// The global pnpmfile every install wires in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) pnpmfile: Option<String>,
    /// pnpm's home, handed to it as `PNPM_HOME` with its `bin` put last on
    /// PATH, which `pnpm add -g` refuses to run without.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) pnpm_home: Option<String>,
    /// Reported, never asked for: the packages not at their pinned version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) outdated: Option<Vec<String>>,
    /// Reported, never asked for: the absent packages installed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) present: Option<Vec<String>>,
    /// Reported, never asked for: whether pnpm holds `config`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) configured: Option<bool>,
    #[serde(
        rename = "_inDesiredState",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub(crate) in_desired_state: Option<bool>,
}

/// Instances and pnpm answers the other modules' tests build.
#[cfg(test)]
pub(crate) mod fixtures {
    use super::Instance;
    use serde_json::{Value, json};

    /// An instance holding `tool` at 1.0.0, with `extra` properties.
    pub(crate) fn instance(extra: &Value) -> Instance {
        let mut instance = json!({"packages": [{"name": "tool", "version": "1.0.0"}]});
        if let (Some(instance), Some(extra)) = (instance.as_object_mut(), extra.as_object()) {
            instance.extend(extra.clone());
        }
        serde_json::from_value(instance).expect("an instance")
    }

    /// An instance keeping `tool` uninstalled.
    pub(crate) fn unwanted() -> Instance {
        instance(&json!({"packages": [{"name": "tool"}], "_exist": false}))
    }

    /// What `pnpm ls -g --json` prints with each of `packages`, a name and
    /// version, installed.
    pub(crate) fn listing(packages: &[(&str, &str)]) -> String {
        let dependencies: serde_json::Map<String, Value> = packages
            .iter()
            .map(|(name, version)| ((*name).to_owned(), json!({"version": version})))
            .collect();
        json!([{"path": "/g", "dependencies": dependencies}]).to_string()
    }
}
