//! A package of an instance's list: its ID, or its ID and the version to
//! install it at when it's missing.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// One package of an instance's list: its ID alone, or its ID and the
/// version to install when it's missing.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum Package {
    /// Installed at whatever version winget picks.
    Id(#[schemars(length(min = 1))] String),
    /// Installed at `version` when missing.
    Pinned(Pinned),
}

/// A package installed at a pinned version when it's missing.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Pinned {
    /// The package ID.
    #[schemars(length(min = 1))]
    pub id: String,
    /// The version to install when the package is missing. An installed
    /// package is left at its version.
    #[schemars(length(min = 1))]
    pub version: String,
}

impl Package {
    /// The package ID.
    #[must_use]
    pub fn id(&self) -> &str {
        match self {
            Package::Id(id) | Package::Pinned(Pinned { id, .. }) => id,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Package, Pinned};

    #[test]
    fn reads_a_bare_package_id() {
        assert_eq!(
            serde_json::from_str::<Package>(r#""Git.Git""#).ok(),
            Some(Package::Id("Git.Git".to_owned()))
        );
    }

    #[test]
    fn reads_a_package_pinned_to_a_version() {
        assert_eq!(
            serde_json::from_str::<Package>(r#"{"id": "Git.Git", "version": "2.50.0"}"#).ok(),
            Some(Package::Pinned(Pinned {
                id: "Git.Git".to_owned(),
                version: "2.50.0".to_owned()
            }))
        );
    }

    /* An option this resource doesn't implement, such as an installer
     * argument, would otherwise be ignored unseen. */
    #[test]
    fn refuses_a_package_with_an_unknown_key() {
        assert!(
            serde_json::from_str::<Package>(
                r#"{"id": "Git.Git", "version": "2.50.0", "scope": "user"}"#
            )
            .is_err()
        );
    }
}
