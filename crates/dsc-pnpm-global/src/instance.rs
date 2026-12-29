//! One instance of the `Dotfiles/PnpmGlobal` resource, as dsc passes it and
//! as it's reported back.

use crate::Package;
use dotfiles_dsc_resource::{Exist, InDesiredState};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// One instance of the resource, as dsc passes it and as it's reported back.
#[derive(Debug, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schemars(title = "PnpmGlobal")]
pub struct Instance {
    /// The packages to keep installed, each at one version, or where _exist
    /// is false, uninstalled, each by name alone.
    #[schemars(length(min = 1))]
    pub(crate) packages: Vec<Package>,
    /// Whether the packages are kept installed or uninstalled. Reported
    /// false once none of an absent instance's packages are installed.
    #[serde(rename = "_exist", default, skip_serializing_if = "Exist::is_true")]
    pub(crate) exist: Exist,
    /// The object pnpm keeps as globalPackagesConfig, set whole when it
    /// differs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<Map<String, Value>>")]
    pub(crate) config: Option<Value>,
    /// The global pnpmfile every install wires in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub(crate) pnpmfile: Option<String>,
    /// pnpm's home, handed to pnpm as `PNPM_HOME` with its bin directory last
    /// on PATH, which pnpm add -g refuses to run without.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub(crate) pnpm_home: Option<String>,
    /// The packages of the list not installed at their pinned version now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("readOnly" = true))]
    pub(crate) outdated: Option<Vec<String>>,
    /// Where _exist is false, the packages of the list installed now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("readOnly" = true))]
    pub(crate) present: Option<Vec<String>>,
    /// Whether pnpm holds config now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("readOnly" = true))]
    pub(crate) configured: Option<bool>,
    #[serde(
        rename = "_inDesiredState",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub(crate) in_desired_state: Option<InDesiredState>,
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
