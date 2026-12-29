//! One instance of the `Dotfiles/Font` resource, as dsc passes it and as it's
//! reported back.

use dotfiles_dsc_resource::InDesiredState;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// One instance of the resource, as dsc passes it and as it's reported back.
#[derive(Debug, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schemars(title = "Font")]
pub struct Instance {
    /// The directory holding the font files.
    #[schemars(length(min = 1))]
    pub(crate) path: PathBuf,
    /// What identifies the fonts' current build, such as the digest of the
    /// download that placed them. Termux reloads its font whenever this
    /// changes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) revision: Option<String>,
    /// On Termux only, a font file directly in path for Termux to use:
    /// ~/.termux/font.ttf links to it, and Termux reloads it whenever the link
    /// or revision changes. Elsewhere it is an error.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub(crate) termux_font: Option<String>,
    /// On Windows, whether every font in path is registered with the user,
    /// and no font gone from it still is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("readOnly" = true))]
    pub(crate) registered: Option<bool>,
    /// Whether ~/.termux/font.ttf links to termuxFont. Reported only for an
    /// instance that names one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("readOnly" = true))]
    pub(crate) termux_linked: Option<bool>,
    /// Whether Termux has reloaded termuxFont at revision. Reported only for
    /// an instance that names one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("readOnly" = true))]
    pub(crate) termux_reloaded: Option<bool>,
    #[serde(
        rename = "_inDesiredState",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub(crate) in_desired_state: Option<InDesiredState>,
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
