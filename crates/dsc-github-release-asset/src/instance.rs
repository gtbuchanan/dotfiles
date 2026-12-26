//! One instance of the `Dotfiles/GitHubReleaseAsset` resource, and what it
//! says on its own about the build it wants.

use crate::release;
use dotfiles_dsc_install::unpack::{self, Unpack};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::Duration;

/// One instance of the resource, as dsc passes it and as it's reported back.
#[derive(Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Instance {
    pub(crate) repo: String,
    pub(crate) tag: String,
    pub(crate) asset: String,
    pub(crate) path: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) strip_components: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) executable: Option<String>,
    #[serde(default = "dotfiles_dsc_resource::default_true")]
    pub(crate) require_immutable: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) check_every: Option<String>,
    #[serde(rename = "_exist", default = "dotfiles_dsc_resource::default_true")]
    pub(crate) exist: bool,
    /// The sha256 the asset must match. When set, only that exact build is
    /// installed, even from a release whose assets could be replaced. In what
    /// the resource reports back, it's the sha256 of the installed build, so
    /// an update shows up as a change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) digest: Option<String>,
    #[serde(
        rename = "_inDesiredState",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub(crate) in_desired_state: Option<bool>,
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
            exist: digest.is_some(),
            digest,
            in_desired_state,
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
    pub(crate) fn check_every(&self) -> Result<Option<Duration>, String> {
        self.check_every
            .as_deref()
            .map(|every| {
                humantime::parse_duration(every)
                    .map_err(|error| format!("checkEvery {every:?} isn't a duration: {error}"))
            })
            .transpose()
    }

    /// How this instance's asset becomes its files.
    pub(crate) fn unpack(&self) -> Result<Unpack, String> {
        unpack::unpack(self.strip_components, self.executable.as_deref())
    }
}
