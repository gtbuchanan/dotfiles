//! Instances, install records and feed entries the modules' tests build.

use crate::instance::Instance;
use crate::wanted::Module;
use serde_json::json;

/// A module named `name` at 1.0.0.
pub(crate) fn module(name: &str) -> Module {
    Module {
        name: name.to_owned(),
        version: "1.0.0".to_owned(),
    }
}

/// An instance keeping each of `names` installed at 1.0.0 from the Gallery.
pub(crate) fn instance(names: &[&str]) -> Instance {
    let modules: Vec<_> = names
        .iter()
        .map(|name| json!({"name": name, "version": "1.0.0"}))
        .collect();
    serde_json::from_value(json!({"modules": modules})).expect("an instance")
}

/// An install record naming `repository` as the module's source.
pub(crate) fn record(repository: &str) -> String {
    format!(
        r#"<Objs><Obj><MS><S N="RepositorySourceLocation">file:///cache</S><S N="Repository">{repository}</S></MS></Obj></Objs>"#
    )
}

/// A feed entry for a package depending on each of `dependencies`.
pub(crate) fn entry(dependencies: &[&str]) -> String {
    let dependencies: Vec<String> = dependencies
        .iter()
        .map(|name| format!("{name}:[1.0.0, ):"))
        .collect();
    format!(
        r#"<entry xmlns="http://www.w3.org/2005/Atom" xmlns:d="http://schemas.microsoft.com/ado/2007/08/dataservices" xmlns:m="http://schemas.microsoft.com/ado/2007/08/dataservices/metadata"><m:properties><d:Dependencies>{}</d:Dependencies><d:PackageHash>qg==</d:PackageHash><d:PackageHashAlgorithm>SHA512</d:PackageHashAlgorithm></m:properties></entry>"#,
        dependencies.join("|")
    )
}
