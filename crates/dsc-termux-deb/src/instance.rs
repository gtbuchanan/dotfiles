//! One instance of the `Dotfiles.Termux/Deb` resource, as dsc passes it and as
//! it's reported back.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// One instance of the resource.
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Instance {
    pub(crate) package: String,
    pub(crate) version: String,
    pub(crate) path: PathBuf,
    /// Reported, never asked for: the version installed now, absent when the
    /// package isn't, so a set that changes it shows as a change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) installed: Option<String>,
    #[serde(
        rename = "_inDesiredState",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub(crate) in_desired_state: Option<bool>,
}

impl Instance {
    /// This instance with `installed` the version installed now, and whether
    /// that is its desired state when known.
    pub(crate) fn actual(
        &self,
        installed: Option<String>,
        in_desired_state: Option<bool>,
    ) -> Instance {
        Instance {
            package: self.package.clone(),
            version: self.version.clone(),
            path: self.path.clone(),
            installed,
            in_desired_state,
        }
    }
}

/// Instances the other modules' tests build.
#[cfg(test)]
pub(crate) mod fixtures {
    use super::Instance;
    use std::path::PathBuf;

    /// An instance pinning `tool` to 1.0.0 from a `.deb` at an absolute path.
    pub(crate) fn instance() -> Instance {
        Instance {
            package: "tool".to_owned(),
            version: "1.0.0".to_owned(),
            // Absolute on every OS the suite runs on; Windows needs a drive.
            path: std::env::temp_dir().join("tool.deb"),
            installed: None,
            in_desired_state: None,
        }
    }

    /// An instance pinning `tool` to 1.0.0 from a `.deb` at a relative path.
    pub(crate) fn relative() -> Instance {
        Instance {
            path: PathBuf::from("tool.deb"),
            ..instance()
        }
    }
}
