//! One instance of the `Dotfiles/GitHubReleaseAsset` resource, and what it
//! says on its own about the build it wants.

use crate::error::Error;
use crate::release;
use dotfiles_dsc_install::unpack::{self, Unpack};
use dotfiles_dsc_resource::{Exist, InDesiredState};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::Duration;

/// One instance of the resource, as dsc passes it and as it's reported back.
#[derive(Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schemars(
    title = "GitHub release asset",
    extend("not" = {"required": ["executable", "stripComponents"]})
)]
pub struct Instance {
    /// The repository, as owner/name.
    #[schemars(regex(pattern = r"^[^/]+/[^/]+$"))]
    pub(crate) repo: String,
    /// The release's tag. A rolling tag such as nightly is followed as its
    /// asset changes.
    #[schemars(length(min = 1))]
    pub(crate) tag: String,
    /// The name of the release asset, a zip or tarball.
    #[schemars(length(min = 1))]
    pub(crate) asset: String,
    /// The directory to extract the asset into.
    #[schemars(length(min = 1))]
    pub(crate) path: PathBuf,
    /// How many leading components to drop from each path in the archive, as
    /// tar's --strip-components.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("default" = 0))]
    pub(crate) strip_components: Option<u32>,
    /// Install the asset as it is, an executable with this name, rather than
    /// extract it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub(crate) executable: Option<String>,
    /// Whether to refuse a release GitHub doesn't report as immutable. Turn it
    /// off for a rolling tag such as nightly.
    #[serde(default = "dotfiles_dsc_resource::default_true")]
    pub(crate) require_immutable: bool,
    /// How long GitHub's confirmation of a mutable release's build stands
    /// before set asks again, as a duration such as 1d or 12h. Without it,
    /// set asks on every run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub(crate) check_every: Option<String>,
    #[serde(rename = "_exist", default)]
    pub(crate) exist: Exist,
    /// The sha256 the asset must match, in hex, with or without GitHub's
    /// sha256: prefix. When set, only that exact build is installed, and
    /// GitHub isn't asked again once it is. In output, the sha256 of the
    /// installed asset, so an update shows up as a change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(regex(pattern = r"^(sha256:)?[0-9a-fA-F]{64}$"))]
    pub(crate) digest: Option<String>,
    #[serde(
        rename = "_inDesiredState",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub(crate) in_desired_state: Option<InDesiredState>,
}

impl Instance {
    /// This instance as installed with `digest`, or absent without one, and
    /// whether that is its desired state when known.
    pub(crate) fn actual(
        &self,
        digest: Option<String>,
        in_desired_state: Option<bool>,
    ) -> Instance {
        Instance {
            repo: self.repo.clone(),
            tag: self.tag.clone(),
            asset: self.asset.clone(),
            path: self.path.clone(),
            strip_components: self.strip_components,
            executable: self.executable.clone(),
            require_immutable: self.require_immutable,
            check_every: self.check_every.clone(),
            exist: Exist(digest.is_some()),
            digest,
            in_desired_state: in_desired_state.map(InDesiredState),
        }
    }

    /* A pin fixes the bytes whatever the release, so it needs no
     * immutability. */
    pub(crate) fn immutability(&self) -> release::Immutability {
        if self.require_immutable && self.pinned().is_none() {
            release::Immutability::Required
        } else {
            release::Immutability::Optional
        }
    }

    /// The pinned sha256, without the `sha256:` prefix GitHub writes before
    /// it.
    pub(crate) fn pinned(&self) -> Option<&str> {
        self.digest
            .as_deref()
            .map(|digest| digest.strip_prefix("sha256:").unwrap_or(digest))
    }

    /// How long GitHub's confirmation of a mutable release stands.
    pub(crate) fn check_every(&self) -> Result<Option<Duration>, Error> {
        self.check_every
            .as_deref()
            .map(|every| {
                humantime::parse_duration(every).map_err(|source| Error::CheckEveryNotDuration {
                    every: every.to_owned(),
                    source,
                })
            })
            .transpose()
    }

    /// How this instance's asset becomes its files.
    pub(crate) fn unpack(&self) -> Result<Unpack, Error> {
        unpack::unpack(self.strip_components, self.executable.as_deref())
            .map_err(Error::InstallStep)
    }
}

/// Instances the other modules' tests build.
#[cfg(test)]
pub(crate) mod fixtures {
    use super::Instance;
    use serde_json::{Value, json};
    use std::path::Path;

    /// An instance installing into `path`, with `extra` properties.
    pub(crate) fn instance(path: &Path, extra: &Value) -> Instance {
        let mut instance = json!({
            "repo": "owner/tool",
            "tag": "1.0.0",
            "asset": "tool.tar.gz",
            "path": path,
        });
        if let (Some(instance), Some(extra)) = (instance.as_object_mut(), extra.as_object()) {
            instance.extend(extra.clone());
        }
        serde_json::from_value(instance).expect("an instance")
    }
}

#[cfg(test)]
mod tests {
    use super::fixtures::instance;
    use crate::error::Error;
    use serde_json::json;
    use std::path::Path;
    use std::time::Duration;

    #[test]
    fn reads_check_every_as_a_duration() {
        let instance = instance(Path::new("tool"), &json!({"checkEvery": "1h"}));
        assert_eq!(
            instance.check_every().ok(),
            Some(Some(Duration::from_hours(1)))
        );
    }

    #[test]
    fn refuses_a_check_every_that_isnt_a_duration() {
        let instance = instance(Path::new("tool"), &json!({"checkEvery": "daily"}));
        assert!(matches!(
            instance.check_every(),
            Err(Error::CheckEveryNotDuration { every, .. }) if every == "daily"
        ));
    }

    #[test]
    fn reads_a_pin_without_its_sha256_prefix() {
        let instance = instance(Path::new("tool"), &json!({"digest": "sha256:aa"}));
        assert_eq!(instance.pinned(), Some("aa"));
    }
}
