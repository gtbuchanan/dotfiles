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
