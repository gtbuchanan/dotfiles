//! One instance of the `Dotfiles/Download` resource, and what it says on its
//! own about the download it wants.

use crate::source::{self, Source};
use dotfiles_dsc_install::render::render_error;
use dotfiles_dsc_install::unpack::{self, Unpack};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// One instance of the resource, as dsc passes it and as it's reported back.
#[derive(Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Instance {
    pub(crate) url: String,
    pub(crate) path: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) checksums: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) strip_components: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) executable: Option<String>,
    #[serde(rename = "_exist", default = "dotfiles_dsc_resource::default_true")]
    pub(crate) exist: bool,
    /// Reported, never asked for: the sha256 of the installed download, so a
    /// set that updates it shows as a change.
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
            url: self.url.clone(),
            path: self.path.clone(),
            sha256: self.sha256.clone(),
            checksums: self.checksums.clone(),
            strip_components: self.strip_components,
            executable: self.executable.clone(),
            exist: digest.is_some(),
            digest,
            in_desired_state,
        }
    }

    /// Where the sha256 the download must have comes from.
    pub(crate) fn source(&self) -> Result<Source, String> {
        source::source(self.sha256.as_deref(), self.checksums.as_deref())
    }

    /// How the download becomes its files.
    pub(crate) fn unpack(&self) -> Result<Unpack, String> {
        unpack::unpack(self.strip_components, self.executable.as_deref())
            .map_err(|error| render_error(&error))
    }

    /// Rejects an instance that can't be applied, before anything runs.
    pub(crate) fn validate(&self) -> Result<(), String> {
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
