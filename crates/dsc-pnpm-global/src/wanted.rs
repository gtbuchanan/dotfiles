//! What an instance asks of pnpm's globals, and how far what pnpm holds is
//! from it.

use crate::error::Error;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// A global package as an instance names it: with a version when the
/// instance keeps its packages, by name alone when it keeps them absent.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Package {
    #[schemars(length(min = 1))]
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub version: Option<String>,
}

/// A global package pinned to one version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pinned {
    pub name: String,
    pub version: String,
}

impl Pinned {
    /// The package as pnpm takes it: `name@version`.
    #[must_use]
    pub fn spec(&self) -> String {
        format!("{}@{}", self.name, self.version)
    }
}

/// What an instance asks of its packages, by its `_exist`.
#[derive(Debug, PartialEq, Eq)]
pub enum Wanted {
    /// Installed, each at its version.
    Pinned(Vec<Pinned>),
    /// Uninstalled, by name.
    Absent(Vec<String>),
}

/// What `packages` ask for under `exist`.
///
/// # Errors
///
/// When a package of an existing instance has no version, or one of an
/// absent instance has one.
pub fn wanted(packages: &[Package], exist: bool) -> Result<Wanted, Error> {
    if exist {
        packages
            .iter()
            .map(|package| match &package.version {
                Some(version) => Ok(Pinned {
                    name: package.name.clone(),
                    version: version.clone(),
                }),
                None => Err(Error::NoVersionToPin {
                    name: package.name.clone(),
                }),
            })
            .collect::<Result<_, _>>()
            .map(Wanted::Pinned)
    } else {
        packages
            .iter()
            .map(|package| match package.version {
                None => Ok(package.name.clone()),
                Some(_) => Err(Error::VersionOnAbsent {
                    name: package.name.clone(),
                }),
            })
            .collect::<Result<_, _>>()
            .map(Wanted::Absent)
    }
}

/// The packages of `wanted` not installed at their pinned version alone, in
/// `wanted`'s order. One listed at another version as well is outdated,
/// since either may be the one on PATH.
#[must_use]
pub fn outdated(wanted: &[Pinned], installed: &BTreeMap<String, BTreeSet<String>>) -> Vec<Pinned> {
    wanted
        .iter()
        .filter(|package| {
            !installed
                .get(&package.name)
                .is_some_and(|versions| versions.len() == 1 && versions.contains(&package.version))
        })
        .cloned()
        .collect()
}

/// The packages of `absent` installed now, in `absent`'s order.
#[must_use]
pub fn present(absent: &[String], installed: &BTreeMap<String, BTreeSet<String>>) -> Vec<String> {
    absent
        .iter()
        .filter(|name| installed.contains_key(*name))
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{Package, Pinned, Wanted, outdated, present, wanted};
    use crate::error::Error;
    use std::collections::{BTreeMap, BTreeSet};

    fn package(name: &str, version: &str) -> Pinned {
        Pinned {
            name: name.to_owned(),
            version: version.to_owned(),
        }
    }

    fn named(name: &str, version: Option<&str>) -> Package {
        Package {
            name: name.to_owned(),
            version: version.map(str::to_owned),
        }
    }

    fn names(names: &[&str]) -> Vec<String> {
        names.iter().map(|&name| name.to_owned()).collect()
    }

    fn versions(pairs: &[(&str, &str)]) -> BTreeMap<String, BTreeSet<String>> {
        pairs
            .iter()
            .fold(BTreeMap::new(), |mut installed, &(name, version)| {
                installed
                    .entry(name.to_owned())
                    .or_insert_with(BTreeSet::new)
                    .insert(version.to_owned());
                installed
            })
    }

    #[test]
    fn lists_a_package_also_listed_at_another_version() {
        let wanted = [package("a", "1.0.0")];
        let installed = versions(&[("a", "1.0.0"), ("a", "2.0.0")]);
        assert_eq!(outdated(&wanted, &installed), wanted);
    }

    #[test]
    fn pins_each_package_of_an_existing_instance() {
        assert_eq!(
            wanted(
                &[named("a", Some("1.0.0")), named("b", Some("2.0.0"))],
                true
            )
            .ok(),
            Some(Wanted::Pinned(vec![
                package("a", "1.0.0"),
                package("b", "2.0.0")
            ]))
        );
    }

    #[test]
    fn rejects_a_package_without_a_version_in_an_existing_instance() {
        assert!(matches!(
            wanted(&[named("a", None)], true),
            Err(Error::NoVersionToPin { name }) if name == "a"
        ));
    }

    #[test]
    fn names_each_package_of_an_absent_instance() {
        assert_eq!(
            wanted(&[named("a", None), named("b", None)], false).ok(),
            Some(Wanted::Absent(names(&["a", "b"])))
        );
    }

    #[test]
    fn rejects_a_package_with_a_version_in_an_absent_instance() {
        assert!(matches!(
            wanted(&[named("a", Some("1.0.0"))], false),
            Err(Error::VersionOnAbsent { name }) if name == "a"
        ));
    }

    #[test]
    fn lists_a_package_that_is_not_installed() {
        let wanted = [package("@openai/codex", "0.177.4")];
        assert_eq!(outdated(&wanted, &BTreeMap::new()), wanted);
    }

    #[test]
    fn lists_a_package_installed_at_another_version() {
        let wanted = [package("@openai/codex", "0.177.4")];
        let installed = versions(&[("@openai/codex", "0.170.0")]);
        assert_eq!(outdated(&wanted, &installed), wanted);
    }

    #[test]
    fn lists_nothing_when_every_package_is_at_its_version() {
        let wanted = [package("@openai/codex", "0.177.4")];
        let installed = versions(&[("@openai/codex", "0.177.4")]);
        assert_eq!(outdated(&wanted, &installed), Vec::<Pinned>::new());
    }

    #[test]
    fn keeps_the_wanted_order() {
        let wanted = [package("b", "1.0.0"), package("a", "1.0.0")];
        assert_eq!(outdated(&wanted, &BTreeMap::new()), wanted);
    }

    #[test]
    fn lists_an_absent_package_that_is_installed() {
        let installed = versions(&[("a", "1.0.0")]);
        assert_eq!(present(&names(&["a"]), &installed), ["a"]);
    }

    #[test]
    fn lists_no_absent_package_that_is_not_installed() {
        let installed = versions(&[("b", "1.0.0")]);
        assert_eq!(present(&names(&["a"]), &installed), Vec::<String>::new());
    }
}
