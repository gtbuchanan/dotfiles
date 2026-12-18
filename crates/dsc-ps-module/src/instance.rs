//! One instance of the resource, as dsc passes it and as it's reported back.
//! Its properties mirror the schema embedded in
//! dsc-ps-module.dsc.resource.json, so a change to one needs the other.

use crate::wanted::Module;
use serde::{Deserialize, Serialize};

const GALLERY: &str = "PSGallery";
const GALLERY_URI: &str = "https://www.powershellgallery.com/api/v2";

fn gallery() -> String {
    GALLERY.to_owned()
}

fn gallery_uri() -> String {
    GALLERY_URI.to_owned()
}

/// One instance of the resource.
#[derive(Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Instance {
    /// The modules to keep installed, each at one version.
    pub modules: Vec<Module>,
    /// The repository the install records name as the modules' source.
    #[serde(default = "gallery")]
    pub repository: String,
    /// The `NuGet` v2 feed the modules come from.
    #[serde(default = "gallery_uri")]
    pub repository_uri: String,
    /// Reported, never asked for: the modules not installed from
    /// `repository` at their version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub missing: Option<Vec<Module>>,
    #[serde(
        rename = "_inDesiredState",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub in_desired_state: Option<bool>,
}

impl Instance {
    /// This instance as installed now: `missing` is what an observation
    /// found, and `in_desired_state` is reported by `test` alone.
    #[must_use]
    pub fn report(&self, missing: Vec<Module>, in_desired_state: Option<bool>) -> Instance {
        Instance {
            modules: self.modules.clone(),
            repository: self.repository.clone(),
            repository_uri: self.repository_uri.clone(),
            missing: Some(missing),
            in_desired_state,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Instance;
    use crate::wanted::Module;
    use serde_json::json;

    fn parse(value: serde_json::Value) -> Result<Instance, serde_json::Error> {
        serde_json::from_value(value)
    }

    fn posh_git() -> serde_json::Value {
        json!([{ "name": "posh-git", "version": "1.1.0" }])
    }

    #[test]
    fn defaults_the_repository_to_the_gallery() {
        let instance = parse(json!({ "modules": posh_git() })).unwrap();
        assert_eq!(instance.repository, "PSGallery");
    }

    #[test]
    fn defaults_the_repository_uri_to_the_gallery_feed() {
        let instance = parse(json!({ "modules": posh_git() })).unwrap();
        assert_eq!(
            instance.repository_uri,
            "https://www.powershellgallery.com/api/v2"
        );
    }

    #[test]
    fn reads_the_repository_uri_in_camel_case() {
        let instance = parse(json!({
            "modules": posh_git(),
            "repositoryUri": "https://feed.example/api/v2",
        }))
        .unwrap();
        assert_eq!(instance.repository_uri, "https://feed.example/api/v2");
    }

    #[test]
    fn rejects_an_unknown_property() {
        assert!(parse(json!({ "modules": posh_git(), "scope": "AllUsers" })).is_err());
    }

    #[test]
    fn reports_the_test_verdict_as_in_desired_state() {
        let instance = parse(json!({ "modules": posh_git() })).unwrap();
        assert_eq!(
            serde_json::to_value(instance.report(Vec::new(), Some(true))).unwrap(),
            json!({
                "modules": posh_git(),
                "repository": "PSGallery",
                "repositoryUri": "https://www.powershellgallery.com/api/v2",
                "missing": [],
                "_inDesiredState": true,
            })
        );
    }

    #[test]
    fn omits_in_desired_state_from_a_report_without_a_verdict() {
        let instance = parse(json!({ "modules": posh_git() })).unwrap();
        let missing = vec![Module {
            name: "posh-git".to_owned(),
            version: "1.1.0".to_owned(),
        }];
        assert_eq!(
            serde_json::to_value(instance.report(missing, None)).unwrap(),
            json!({
                "modules": posh_git(),
                "repository": "PSGallery",
                "repositoryUri": "https://www.powershellgallery.com/api/v2",
                "missing": posh_git(),
            })
        );
    }
}
