//! One instance of the `Dotfiles/Font` resource, as dsc passes it and as it's
//! reported back.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// One instance of the resource, as dsc passes it and as it's reported back.
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Instance {
    pub(crate) path: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) revision: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) termux_font: Option<String>,
    /// Reported, never asked for, on Windows: whether every font in `path` is
    /// registered with the user, and no font gone from it still is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) registered: Option<bool>,
    /// Reported, never asked for, when the instance names a `termuxFont`:
    /// whether Termux's font file links to it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) termux_linked: Option<bool>,
    /// Reported, never asked for, when the instance names a `termuxFont`:
    /// whether Termux has reloaded it at `revision`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) termux_reloaded: Option<bool>,
    #[serde(
        rename = "_inDesiredState",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub(crate) in_desired_state: Option<bool>,
}

/// Instances the other modules' tests build.
#[cfg(test)]
pub(crate) mod fixtures {
    use super::Instance;
    use std::path::Path;

    /// An instance making the fonts in `path` available, with `termux_font`
    /// the terminal's when given.
    pub(crate) fn instance(path: &Path, termux_font: Option<&str>) -> Instance {
        Instance {
            path: path.to_path_buf(),
            revision: Some("1".to_owned()),
            termux_font: termux_font.map(str::to_owned),
            registered: None,
            termux_linked: None,
            termux_reloaded: None,
            in_desired_state: None,
        }
    }
}
