//! One instance of the `Dotfiles/Download` resource, and what it says on its
//! own about the download it wants.

use crate::error::Error;
use crate::source::{self, Source};
use dotfiles_dsc_install::unpack::{self, Unpack};
use dotfiles_dsc_resource::{Exist, InDesiredState};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// One instance of the resource, as dsc passes it and as it's reported back.
#[derive(Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schemars(
    title = "Download",
    extend(
        "oneOf" = [{"required": ["sha256"]}, {"required": ["checksums"]}],
        "not" = {"required": ["executable", "stripComponents"]},
    )
)]
pub struct Instance {
    /// The URL to download. The install follows it: a new URL, such as one
    /// naming another version, downloads again.
    #[schemars(length(min = 1))]
    pub(crate) url: String,
    /// The directory to install the download into.
    #[schemars(length(min = 1))]
    pub(crate) path: PathBuf,
    /// The download's sha256, as hex.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(regex(pattern = r"^[0-9A-Fa-f]{64}$"))]
    pub(crate) sha256: Option<String>,
    /// The URL of a sums file that publishes the download's sha256 under its
    /// file name, the last segment of url's path.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub(crate) checksums: Option<String>,
    /// How many leading components to drop from each path in the archive, as
    /// tar's --strip-components.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("default" = 0))]
    pub(crate) strip_components: Option<u32>,
    /// Install the download as it is, an executable with this name, rather
    /// than extract it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub(crate) executable: Option<String>,
    #[serde(rename = "_exist", default)]
    pub(crate) exist: Exist,
    /// The sha256 of the installed download. Reported, never asked for, so a
    /// set that updates it shows as a change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("readOnly" = true))]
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
            url: self.url.clone(),
            path: self.path.clone(),
            sha256: self.sha256.clone(),
            checksums: self.checksums.clone(),
            strip_components: self.strip_components,
            executable: self.executable.clone(),
            exist: Exist(digest.is_some()),
            digest,
            in_desired_state: in_desired_state.map(InDesiredState),
        }
    }

    /// Where the sha256 the download must have comes from.
    pub(crate) fn source(&self) -> Result<Source, Error> {
        source::source(self.sha256.as_deref(), self.checksums.as_deref())
    }

    /// How the download becomes its files.
    pub(crate) fn unpack(&self) -> Result<Unpack, Error> {
        unpack::unpack(self.strip_components, self.executable.as_deref())
            .map_err(Error::InstallStep)
    }

    /// Rejects an instance that can't be applied, before anything runs.
    pub(crate) fn validate(&self) -> Result<(), Error> {
        self.source()?;
        self.unpack()?;
        Ok(())
    }
}

/// Instances the other modules' tests build.
#[cfg(test)]
pub(crate) mod fixtures {
    use super::Instance;
    use serde_json::{Value, json};
    use std::path::Path;

    /// The URL fixture instances download.
    pub(crate) const URL: &str = "https://example.test/v1/tool.tar.gz";

    /// An instance downloading `URL` into `path`, with `extra` properties.
    pub(crate) fn instance(path: &Path, extra: &Value) -> Instance {
        let mut instance = json!({"url": URL, "path": path});
        if let (Some(instance), Some(extra)) = (instance.as_object_mut(), extra.as_object()) {
            instance.extend(extra.clone());
        }
        serde_json::from_value(instance).expect("an instance")
    }
}
