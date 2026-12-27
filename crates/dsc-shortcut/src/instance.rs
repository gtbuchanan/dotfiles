//! One instance of the `Dotfiles.Windows/Shortcut` resource, as dsc passes it
//! and as it's reported back.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// One instance of the resource, as dsc passes it and as it's reported back.
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Instance {
    pub(crate) path: PathBuf,
    pub(crate) target: String,
    #[serde(rename = "_exist", default = "dotfiles_dsc_resource::default_true")]
    pub(crate) exist: bool,
    #[serde(
        rename = "_inDesiredState",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub(crate) in_desired_state: Option<bool>,
}

impl Instance {
    /// The link at this instance's path, whose target is `actual` or which
    /// is missing when that's none, reported as an instance: its own target
    /// when it exists, the requested one when it doesn't.
    pub(crate) fn report(&self, actual: Option<String>, in_desired_state: Option<bool>) -> Self {
        Self {
            path: self.path.clone(),
            exist: actual.is_some(),
            target: actual.unwrap_or_else(|| self.target.clone()),
            in_desired_state,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::fixtures::{TARGET, instance, reported};
    use serde_json::json;

    #[test]
    fn reports_an_existing_link_with_its_own_target() {
        assert_eq!(
            reported(&instance(true).report(Some(r"C:\Old.exe".to_owned()), Some(false))),
            json!({
                "path": r"C:\Links\WezTerm.lnk",
                "target": r"C:\Old.exe",
                "_exist": true,
                "_inDesiredState": false,
            })
        );
    }

    #[test]
    fn reports_a_missing_link_with_the_requested_target() {
        assert_eq!(
            reported(&instance(true).report(None, None)),
            json!({"path": r"C:\Links\WezTerm.lnk", "target": TARGET, "_exist": false})
        );
    }
}
