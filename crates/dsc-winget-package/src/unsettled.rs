//! How far a list is from what its instance asks, and what settles it.

use crate::package::Package;
use std::collections::BTreeSet;

/// The packages of an instance winget doesn't hold as the instance asks,
/// by the instance's `_exist`.
#[derive(Debug, PartialEq, Eq)]
pub enum Unsettled {
    /// Kept installed: the packages not installed now.
    Missing(Vec<Package>),
    /// Kept uninstalled: the packages installed now.
    Present(Vec<Package>),
}

/// How far `packages` are from `exist`, asking `installed` about each,
/// each package named once whatever its case, in the list's order.
///
/// # Errors
///
/// When `installed` fails for a package.
pub fn unsettled(
    packages: &[Package],
    exist: bool,
    mut installed: impl FnMut(&str) -> Result<bool, String>,
) -> Result<Unsettled, String> {
    let mut seen = BTreeSet::new();
    let mut off = Vec::new();
    for package in packages {
        let id = package.id();
        if seen.insert(id.to_lowercase()) && installed(id)? != exist {
            off.push(package.clone());
        }
    }
    Ok(if exist {
        Unsettled::Missing(off)
    } else {
        Unsettled::Present(off)
    })
}

impl Unsettled {
    /// The packages unsettled.
    #[must_use]
    pub fn packages(&self) -> &[Package] {
        match self {
            Unsettled::Missing(packages) | Unsettled::Present(packages) => packages,
        }
    }

    /// The IDs of the packages unsettled, in order.
    #[must_use]
    pub fn ids(&self) -> Vec<String> {
        self.packages()
            .iter()
            .map(|package| package.id().to_owned())
            .collect()
    }

    /// Whether winget holds the instance as it asks.
    #[must_use]
    pub fn is_settled(&self) -> bool {
        self.packages().is_empty()
    }

    /// The `_exist` to report: true unless the instance keeps its packages
    /// uninstalled and none is installed.
    #[must_use]
    pub fn exist(&self) -> bool {
        match self {
            Unsettled::Missing(_) => true,
            Unsettled::Present(ids) => !ids.is_empty(),
        }
    }

    /// The `winget uninstall` argument lists that remove these packages
    /// from `source`, one run per package, since `winget import` has no
    /// counterpart that removes. Missing packages install through one
    /// import, so they need none.
    #[must_use]
    pub fn uninstalls(&self, source: &str) -> Vec<Vec<String>> {
        let Unsettled::Present(_) = self else {
            return Vec::new();
        };
        self.ids()
            .iter()
            .map(|id| {
                [
                    "uninstall",
                    "--id",
                    id.as_str(),
                    "--exact",
                    "--source",
                    source,
                    "--silent",
                    "--accept-source-agreements",
                    "--disable-interactivity",
                ]
                .map(str::to_owned)
                .to_vec()
            })
            .collect()
    }

    /// Where a `set` left packages unsettled, the error that names them.
    #[must_use]
    pub fn leftover(&self) -> Option<String> {
        let state = match self {
            Unsettled::Missing(_) => "uninstalled",
            Unsettled::Present(_) => "installed",
        };
        (!self.is_settled()).then(|| format!("winget left {} {state}", self.ids().join(" ")))
    }
}

#[cfg(test)]
mod tests {
    use super::{Unsettled, unsettled};
    use crate::package::Package;

    fn ids(ids: &[&str]) -> Vec<Package> {
        ids.iter().map(|&id| Package::Id(id.to_owned())).collect()
    }

    fn strings(args: &[&str]) -> Vec<String> {
        args.iter().map(|&arg| arg.to_owned()).collect()
    }

    #[test]
    fn reports_the_packages_not_installed_of_a_list_kept_installed() {
        let packages = ids(&["7zip.7zip", "Git.Git", "Brave.Brave"]);

        assert_eq!(
            unsettled(&packages, true, |id| Ok(id == "Git.Git")),
            Ok(Unsettled::Missing(ids(&["7zip.7zip", "Brave.Brave"])))
        );
    }

    #[test]
    fn reports_the_packages_installed_of_a_list_kept_uninstalled() {
        let packages = ids(&["7zip.7zip", "Git.Git"]);

        assert_eq!(
            unsettled(&packages, false, |id| Ok(id == "Git.Git")),
            Ok(Unsettled::Present(ids(&["Git.Git"])))
        );
    }

    #[test]
    fn names_a_package_listed_twice_in_different_case_once() {
        let packages = ids(&["Git.Git", "git.git"]);

        assert_eq!(
            unsettled(&packages, true, |_| Ok(false)),
            Ok(Unsettled::Missing(ids(&["Git.Git"])))
        );
    }

    #[test]
    fn fails_when_winget_fails_for_a_package() {
        let packages = ids(&["Git.Git"]);

        assert!(unsettled(&packages, true, |_| Err("boom".to_owned())).is_err());
    }

    /* Missing packages install through one `winget import` instead. */
    #[test]
    fn runs_no_uninstall_for_a_missing_package() {
        assert_eq!(
            Unsettled::Missing(ids(&["Git.Git"])).uninstalls("winget"),
            Vec::<Vec<String>>::new()
        );
    }

    #[test]
    fn uninstalls_each_present_package() {
        assert_eq!(
            Unsettled::Present(ids(&["Git.Git"])).uninstalls("winget"),
            vec![strings(&[
                "uninstall",
                "--id",
                "Git.Git",
                "--exact",
                "--source",
                "winget",
                "--silent",
                "--accept-source-agreements",
                "--disable-interactivity",
            ])]
        );
    }

    #[test]
    fn names_the_packages_a_set_left_missing() {
        assert_eq!(
            Unsettled::Missing(ids(&["Git.Git", "Brave.Brave"])).leftover(),
            Some("winget left Git.Git Brave.Brave uninstalled".to_owned())
        );
    }

    #[test]
    fn leaves_nothing_to_report_once_settled() {
        assert_eq!(Unsettled::Missing(Vec::new()).leftover(), None);
    }
}
