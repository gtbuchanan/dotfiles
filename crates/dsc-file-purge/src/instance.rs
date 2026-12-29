//! One instance of the `Dotfiles/FilePurge` resource, as dsc passes it and as
//! it's reported back.

use dotfiles_dsc_resource::InDesiredState;
use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};
use std::path::PathBuf;

/// One instance of the resource, as dsc passes it and as it's reported back.
#[derive(Debug, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schemars(title = "File purge")]
pub struct Instance {
    /// The directory to purge. Its subdirectories are left alone.
    #[schemars(length(min = 1))]
    pub(crate) directory: PathBuf,
    /// The extension of the files to delete, without its dot, matched
    /// ignoring case.
    #[schemars(length(min = 1), regex(pattern = r"^[^.]"))]
    pub(crate) extension: String,
    /// The names of the matching files the directory holds.
    #[serde(default, deserialize_with = "refuse_files")]
    #[schemars(extend("readOnly" = true))]
    pub(crate) files: Vec<String>,
    #[serde(
        rename = "_inDesiredState",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub(crate) in_desired_state: Option<InDesiredState>,
}

impl Instance {
    /// The directory, holding `files` that match, reported as an instance.
    pub(crate) fn report(&self, files: Vec<String>, in_desired_state: Option<bool>) -> Self {
        Self {
            directory: self.directory.clone(),
            extension: self.extension.clone(),
            files,
            in_desired_state: in_desired_state.map(InDesiredState),
        }
    }
}

/*
 * Refuses `files` as input. `skip_deserializing` would refuse it too, through
 * deny_unknown_fields, but it also drops the field from the derived schema.
 */
fn refuse_files<'de, D: Deserializer<'de>>(_: D) -> Result<Vec<String>, D::Error> {
    Err(serde::de::Error::custom(
        "files is reported, never declared",
    ))
}

#[cfg(test)]
mod tests {
    use super::Instance;
    use serde_json::json;

    #[test]
    fn reports_the_matching_files() {
        let declared: Instance =
            serde_json::from_value(json!({"directory": "desktop", "extension": "lnk"}))
                .expect("an instance");
        assert_eq!(
            serde_json::to_value(declared.report(vec!["a.lnk".to_owned()], Some(false)))
                .expect("JSON"),
            json!({
                "directory": "desktop",
                "extension": "lnk",
                "files": ["a.lnk"],
                "_inDesiredState": false,
            })
        );
    }

    #[test]
    fn refuses_files_given_as_input() {
        let declared = serde_json::from_value::<Instance>(
            json!({"directory": "desktop", "extension": "lnk", "files": ["a.lnk"]}),
        );
        assert!(declared.is_err());
    }
}
