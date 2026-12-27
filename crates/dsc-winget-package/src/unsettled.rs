//! How far a list is from what its instance asks, and what settles it.

use crate::package::Package;

/// The packages of an instance winget doesn't hold as the instance asks,
/// by the instance's `_exist`.
pub type Unsettled = dotfiles_dsc_list::Unsettled<Package>;

/// How far `packages` are from `exist`, asking `installed` about each
/// package's ID, by `dotfiles_dsc_list::unsettled`'s rules.
///
/// # Errors
///
/// When `installed` fails for a package.
pub fn unsettled<E>(
    packages: &[Package],
    exist: bool,
    mut installed: impl FnMut(&str) -> Result<bool, E>,
) -> Result<Unsettled, E> {
    dotfiles_dsc_list::try_unsettled(packages, exist, Package::id, |package| {
        installed(package.id())
    })
}

/// The IDs of the packages `unsettled` names, in order.
#[must_use]
pub fn ids(unsettled: &Unsettled) -> Vec<String> {
    unsettled
        .items()
        .iter()
        .map(|package| package.id().to_owned())
        .collect()
}

/// The `winget uninstall` argument lists that remove the packages
/// `unsettled` names from `source`, one run per package, since
/// `winget import` has no counterpart that removes. Missing packages install
/// through one import, so they need none.
#[must_use]
pub fn uninstalls(unsettled: &Unsettled, source: &str) -> Vec<Vec<String>> {
    let Unsettled::Present(_) = unsettled else {
        return Vec::new();
    };
    ids(unsettled)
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

#[cfg(test)]
mod tests {
    use super::{Unsettled, uninstalls, unsettled};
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
            unsettled(&packages, true, |id| Ok::<_, String>(id == "Git.Git")),
            Ok(Unsettled::Missing(ids(&["7zip.7zip", "Brave.Brave"])))
        );
    }

    #[test]
    fn reports_the_packages_installed_of_a_list_kept_uninstalled() {
        let packages = ids(&["7zip.7zip", "Git.Git"]);

        assert_eq!(
            unsettled(&packages, false, |id| Ok::<_, String>(id == "Git.Git")),
            Ok(Unsettled::Present(ids(&["Git.Git"])))
        );
    }

    #[test]
    fn names_a_package_listed_twice_in_different_case_once() {
        let packages = ids(&["Git.Git", "git.git"]);

        assert_eq!(
            unsettled(&packages, true, |_| Ok::<_, String>(false)),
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
            uninstalls(&Unsettled::Missing(ids(&["Git.Git"])), "winget"),
            Vec::<Vec<String>>::new()
        );
    }

    #[test]
    fn uninstalls_each_present_package() {
        assert_eq!(
            uninstalls(&Unsettled::Present(ids(&["Git.Git"])), "winget"),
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
}
