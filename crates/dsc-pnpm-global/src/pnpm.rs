//! pnpm's side of the resource: reading what its commands print, and the
//! arguments that change its globals.

use crate::error::Error;
use crate::wanted::Pinned;
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The installed globals, name to every version pnpm lists it at, from the
/// output of `pnpm ls -g --json --depth 0`. Each install has a directory of
/// its own, so a package can be listed in more than one.
///
/// # Errors
///
/// When the output isn't the JSON that command prints.
pub fn installed(output: &str) -> Result<BTreeMap<String, BTreeSet<String>>, Error> {
    /// One global directory, as `pnpm ls` reports it. pnpm leaves out
    /// `dependencies` when the directory holds none.
    #[derive(Deserialize)]
    struct Listing {
        #[serde(default)]
        dependencies: BTreeMap<String, Installed>,
    }

    #[derive(Deserialize)]
    struct Installed {
        version: String,
    }

    let listings: Vec<Listing> =
        serde_json::from_str(output).map_err(|source| Error::ListingUnreadable { source })?;
    Ok(listings
        .into_iter()
        .flat_map(|listing| listing.dependencies)
        .fold(BTreeMap::new(), |mut versions, (name, installed)| {
            versions
                .entry(name)
                .or_insert_with(BTreeSet::new)
                .insert(installed.version);
            versions
        }))
}

/// Whether `wanted` is the `globalPackagesConfig` pnpm holds, from the output
/// of `pnpm config get -g --json globalPackagesConfig`.
///
/// # Errors
///
/// When the output isn't JSON.
pub fn configured(output: &str, wanted: &Value) -> Result<bool, Error> {
    let held: Value =
        serde_json::from_str(output).map_err(|source| Error::ConfigUnreadable { source })?;
    Ok(&held == wanted)
}

/// The arguments to pnpm that install `packages` globally, wiring `pnpmfile`
/// as the global pnpmfile when there is one.
#[must_use]
pub fn add_args(pnpmfile: Option<&str>, packages: &[Pinned]) -> Vec<String> {
    ["add".to_owned(), "-g".to_owned()]
        .into_iter()
        .chain(pnpmfile.map(|path| format!("--config.global-pnpmfile={path}")))
        .chain(packages.iter().map(Pinned::spec))
        .collect()
}

/// The PATH pnpm runs with: `inherited`, then `home`'s `bin`, which
/// `pnpm add -g` refuses to run without. Last, so a stray pnpm left in that
/// `bin` can't win over the one the inherited PATH finds.
#[must_use]
pub fn search_path(home: Option<&Path>, inherited: &[PathBuf]) -> Vec<PathBuf> {
    inherited
        .iter()
        .cloned()
        .chain(home.map(|home| home.join("bin")))
        .collect()
}

/// The arguments to pnpm that uninstall the globals `names`.
#[must_use]
pub fn remove_args(names: &[String]) -> Vec<String> {
    ["remove".to_owned(), "-g".to_owned()]
        .into_iter()
        .chain(names.iter().cloned())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{add_args, configured, installed, remove_args, search_path};
    use crate::error::Error;
    use crate::wanted::Pinned;
    use serde_json::json;
    use std::collections::{BTreeMap, BTreeSet};
    use std::path::{Path, PathBuf};

    #[test]
    fn searches_the_inherited_path_before_the_home_bin() {
        let inherited = [PathBuf::from("/shims"), PathBuf::from("/usr/bin")];
        assert_eq!(
            search_path(Some(Path::new("/pnpm")), &inherited),
            [
                PathBuf::from("/shims"),
                PathBuf::from("/usr/bin"),
                Path::new("/pnpm").join("bin")
            ]
        );
    }

    fn package(name: &str, version: &str) -> Pinned {
        Pinned {
            name: name.to_owned(),
            version: version.to_owned(),
        }
    }

    fn versions(pairs: &[(&str, &[&str])]) -> BTreeMap<String, BTreeSet<String>> {
        pairs
            .iter()
            .map(|&(name, versions)| {
                (
                    name.to_owned(),
                    versions.iter().map(|&version| version.to_owned()).collect(),
                )
            })
            .collect()
    }

    #[test]
    fn reads_each_version_a_package_is_listed_at() {
        let output = r#"[
            {"path":"/g/v11","dependencies":{"a":{"version":"1.0.0"}}},
            {"path":"/g/v11","dependencies":{"a":{"version":"2.0.0"}}}]"#;
        assert_eq!(
            installed(output).ok(),
            Some(versions(&[("a", &["1.0.0", "2.0.0"])]))
        );
    }

    #[test]
    fn reads_each_installed_version() {
        let output = r#"[{"path":"/g/v11","private":true,"dependencies":{
            "@openai/codex":{"from":"@openai/codex","version":"0.177.4","path":"/g/a"},
            "@playwright/cli":{"from":"@playwright/cli","version":"0.1.26","path":"/g/b"}}}]"#;
        assert_eq!(
            installed(output).ok(),
            Some(versions(&[
                ("@openai/codex", &["0.177.4"]),
                ("@playwright/cli", &["0.1.26"])
            ]))
        );
    }

    #[test]
    fn reads_no_globals_from_an_empty_install() {
        assert_eq!(
            installed(r#"[{"path":"/g/v11","private":true,"dependencies":{}}]"#).ok(),
            Some(BTreeMap::new())
        );
    }

    #[test]
    fn reads_no_globals_when_pnpm_omits_dependencies() {
        assert_eq!(
            installed(r#"[{"path":"/g/v11","private":true}]"#).ok(),
            Some(BTreeMap::new())
        );
    }

    #[test]
    fn rejects_output_that_is_not_json() {
        assert!(matches!(
            installed("ERR_PNPM_NO_GLOBAL_BIN_DIR"),
            Err(Error::ListingUnreadable { .. })
        ));
    }

    #[test]
    fn finds_an_equal_config_configured() {
        let output =
            r#"{"skills":{"dirs":[".agents/skills"]},"permissions":{"core-js":{"build":false}}}"#;
        let wanted = json!({
            "permissions": {"core-js": {"build": false}},
            "skills": {"dirs": [".agents/skills"]}
        });
        assert_eq!(configured(output, &wanted).ok(), Some(true));
    }

    #[test]
    fn finds_a_differing_config_unconfigured() {
        let wanted = json!({"permissions": {"core-js": {"build": false}}});
        assert_eq!(
            configured(r#"{"permissions":{"core-js":{"build":true}}}"#, &wanted).ok(),
            Some(false)
        );
    }

    #[test]
    fn finds_an_unset_config_unconfigured() {
        let wanted = json!({"permissions": {}});
        assert_eq!(configured("null\n", &wanted).ok(), Some(false));
    }

    #[test]
    fn rejects_a_config_that_is_not_json() {
        assert!(matches!(
            configured("undefined\n", &json!({})),
            Err(Error::ConfigUnreadable { .. })
        ));
    }

    #[test]
    fn installs_each_package_at_its_version() {
        assert_eq!(
            add_args(
                None,
                &[package("@openai/codex", "0.177.4"), package("a", "1.0.0")]
            ),
            ["add", "-g", "@openai/codex@0.177.4", "a@1.0.0"]
        );
    }

    #[test]
    fn wires_the_global_pnpmfile() {
        assert_eq!(
            add_args(Some("/repo/pnpmfile.cjs"), &[package("a", "1.0.0")]),
            [
                "add",
                "-g",
                "--config.global-pnpmfile=/repo/pnpmfile.cjs",
                "a@1.0.0"
            ]
        );
    }

    #[test]
    fn uninstalls_each_named_package() {
        assert_eq!(
            remove_args(&["@bitwarden/cli".to_owned(), "a".to_owned()]),
            ["remove", "-g", "@bitwarden/cli", "a"]
        );
    }
}
