//! One instance of the `Dotfiles/FilePurge` resource, as dsc passes it and as
//! it's reported back.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// One instance of the resource, as dsc passes it and as it's reported back.
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Instance {
    pub(crate) directory: PathBuf,
    pub(crate) extension: String,
    /// The matching files found, reported and never read.
    #[serde(default, skip_deserializing)]
    pub(crate) files: Vec<String>,
    #[serde(
        rename = "_inDesiredState",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub(crate) in_desired_state: Option<bool>,
}

impl Instance {
    /// The directory, holding `files` that match, reported as an instance.
    pub(crate) fn report(&self, files: Vec<String>, in_desired_state: Option<bool>) -> Self {
        Self {
            directory: self.directory.clone(),
            extension: self.extension.clone(),
            files,
            in_desired_state,
        }
    }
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
