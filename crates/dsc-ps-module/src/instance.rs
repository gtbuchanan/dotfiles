//! One instance of the resource, as dsc passes it and as it's reported back.
//! The manifest's embedded schema is generated from it.

use crate::wanted::Module;
use schemars::JsonSchema;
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
#[derive(Debug, Deserialize, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schemars(title = "PSModule")]
pub struct Instance {
    /// The modules to keep installed, each at one version.
    #[schemars(length(min = 1), extend("uniqueItems" = true))]
    pub modules: Vec<Module>,
    /// The repository the install records name as the modules' source, as
    /// `PSResourceGet` registers it.
    #[serde(default = "gallery")]
    #[schemars(length(min = 1))]
    pub repository: String,
    /// The `NuGet` v2 feed the modules come from, which the install records
    /// name as their source location.
    #[serde(default = "gallery_uri")]
    #[schemars(length(min = 1))]
    pub repository_uri: String,
    /// The modules of the list not installed from repository at their version
    /// now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("readOnly" = true))]
    pub missing: Option<Vec<Module>>,
}

impl Instance {
    /// This instance as installed now, with `missing` as an observation found
    /// it.
    #[must_use]
    pub fn report(&self, missing: Vec<Module>) -> Instance {
        Instance {
            modules: self.modules.clone(),
            repository: self.repository.clone(),
            repository_uri: self.repository_uri.clone(),
            missing: Some(missing),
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
    fn reports_the_modules_an_observation_found_missing() {
        let instance = parse(json!({ "modules": posh_git() })).unwrap();
        let missing = vec![Module {
            name: "posh-git".to_owned(),
            version: "1.1.0".to_owned(),
        }];
        assert_eq!(
            serde_json::to_value(instance.report(missing)).unwrap(),
            json!({
                "modules": posh_git(),
                "repository": "PSGallery",
                "repositoryUri": "https://www.powershellgallery.com/api/v2",
                "missing": posh_git(),
            })
        );
    }
}
