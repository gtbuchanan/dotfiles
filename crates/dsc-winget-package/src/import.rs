//! Installing missing packages through one `winget import`.

use crate::error::Error;
use crate::package::{Package, Pinned};
use serde::{Deserialize, Serialize};

/// What `winget import` needs to know about a source: every field its
/// schema requires, as `winget source export` reports them.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct SourceDetails {
    name: String,
    argument: String,
    identifier: String,
    #[serde(rename = "Type")]
    kind: String,
}

/// The details of `source`, from what `winget source export` printed, one
/// JSON object per source.
///
/// # Errors
///
/// When no line describes `source` in the shape this module knows.
pub fn source_details(printed: &str, source: &str) -> Result<SourceDetails, Error> {
    /// One line of `winget source export`.
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Exported {
        name: String,
        arg: String,
        identifier: String,
        #[serde(rename = "Type")]
        kind: String,
    }
    printed
        .lines()
        .filter_map(|line| serde_json::from_str::<Exported>(line).ok())
        .find(|exported| exported.name == source)
        .map(|exported| SourceDetails {
            name: exported.name,
            argument: exported.arg,
            identifier: exported.identifier,
            kind: exported.kind,
        })
        .ok_or_else(|| Error::NoSource {
            name: source.to_owned(),
        })
}

/// An import file installing `packages` from the source `details` describe,
/// each at its pinned version where it has one.
#[must_use]
pub fn import_document(details: &SourceDetails, packages: &[Package]) -> String {
    let packages: Vec<serde_json::Value> = packages
        .iter()
        .map(|package| match package {
            Package::Id(id) => serde_json::json!({ "PackageIdentifier": id }),
            Package::Pinned(Pinned { id, version }) => {
                serde_json::json!({ "PackageIdentifier": id, "Version": version })
            }
        })
        .collect();
    serde_json::json!({
        "$schema": "https://aka.ms/winget-packages.schema.2.0.json",
        "Sources": [{ "Packages": packages, "SourceDetails": details }],
    })
    .to_string()
}

/// The `winget import` arguments that install what the file at `file`
/// lists. `--no-upgrade` leaves a package installed meanwhile as it is, and
/// without `--ignore-versions` a pinned package installs at its version.
#[must_use]
pub fn import_args(file: &str) -> Vec<String> {
    [
        "import",
        "--import-file",
        file,
        "--no-upgrade",
        "--accept-package-agreements",
        "--accept-source-agreements",
        "--disable-interactivity",
    ]
    .map(str::to_owned)
    .to_vec()
}

#[cfg(test)]
mod tests {
    use super::{SourceDetails, import_args, import_document, source_details};
    use crate::error::Error;
    use crate::package::{Package, Pinned};

    fn ids(ids: &[&str]) -> Vec<Package> {
        ids.iter().map(|&id| Package::Id(id.to_owned())).collect()
    }

    fn strings(args: &[&str]) -> Vec<String> {
        args.iter().map(|&arg| arg.to_owned()).collect()
    }

    /* The lines `winget source export` prints, one per source. */
    const SOURCES: &str = concat!(
        r#"{"Arg":"https://storeedgefd.dsx.mp.microsoft.com/v9.0","Data":"","Explicit":false,"Identifier":"StoreEdgeFD","Name":"msstore","Priority":0,"Type":"Microsoft.Rest"}"#,
        "\n",
        r#"{"Arg":"https://cdn.winget.microsoft.com/cache","Data":"Microsoft.Winget.Source_8wekyb3d8bbwe","Explicit":false,"Identifier":"Microsoft.Winget.Source_8wekyb3d8bbwe","Name":"winget","Priority":0,"Type":"Microsoft.PreIndexed.Package"}"#,
        "\n"
    );

    fn winget_details() -> SourceDetails {
        source_details(SOURCES, "winget").unwrap()
    }

    #[test]
    fn reads_the_details_of_the_source_named() {
        assert_eq!(
            source_details(SOURCES, "msstore")
                .map(|details| serde_json::to_value(details).unwrap())
                .ok(),
            Some(serde_json::json!({
                "Name": "msstore",
                "Argument": "https://storeedgefd.dsx.mp.microsoft.com/v9.0",
                "Identifier": "StoreEdgeFD",
                "Type": "Microsoft.Rest"
            }))
        );
    }

    #[test]
    fn fails_for_a_source_winget_does_not_have() {
        assert!(matches!(
            source_details(SOURCES, "other").map(|_| ()),
            Err(Error::NoSource { name }) if name == "other"
        ));
    }

    #[test]
    fn imports_each_package_from_the_source() {
        let document: serde_json::Value =
            serde_json::from_str(&import_document(&winget_details(), &ids(&["Git.Git"]))).unwrap();

        assert_eq!(
            document["Sources"][0]["Packages"],
            serde_json::json!([{"PackageIdentifier": "Git.Git"}])
        );
    }

    #[test]
    fn imports_a_pinned_package_at_its_version() {
        let pinned = Package::Pinned(Pinned {
            id: "Git.Git".to_owned(),
            version: "2.50.0".to_owned(),
        });

        let document: serde_json::Value =
            serde_json::from_str(&import_document(&winget_details(), &[pinned])).unwrap();

        assert_eq!(
            document["Sources"][0]["Packages"],
            serde_json::json!([{"PackageIdentifier": "Git.Git", "Version": "2.50.0"}])
        );
    }

    /* winget refuses an import whose source names fewer fields. */
    #[test]
    fn names_the_source_with_every_field_winget_requires() {
        let document: serde_json::Value =
            serde_json::from_str(&import_document(&winget_details(), &ids(&["Git.Git"]))).unwrap();

        assert_eq!(
            document["Sources"][0]["SourceDetails"],
            serde_json::json!({
                "Name": "winget",
                "Argument": "https://cdn.winget.microsoft.com/cache",
                "Identifier": "Microsoft.Winget.Source_8wekyb3d8bbwe",
                "Type": "Microsoft.PreIndexed.Package"
            })
        );
    }

    #[test]
    fn imports_without_upgrading_or_ignoring_versions() {
        assert_eq!(
            import_args("C:/t/import.json"),
            strings(&[
                "import",
                "--import-file",
                "C:/t/import.json",
                "--no-upgrade",
                "--accept-package-agreements",
                "--accept-source-agreements",
                "--disable-interactivity",
            ])
        );
    }
}
