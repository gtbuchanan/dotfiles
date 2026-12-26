//! What `set` decides about an instance, as pure functions of what the
//! resource found: which modules are missing, whether the feed's packages
//! can be installed together, what to download, and whether the install
//! left anything out.

use crate::gallery::{self, Package};
use crate::instance::Instance;
use crate::record;
use crate::wanted::{Module, require_dependencies};
use dotfiles_dsc_install::digest::Digest;
use std::path::Path;

/// One package `set` downloads into its cache.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Download {
    pub(crate) url: String,
    /// The name `PSResourceGet` looks for in a local repository.
    pub(crate) file: String,
    pub(crate) digest: Digest,
}

/// Whether `record`, the install record of one of `instance`'s modules,
/// says it came from the instance's repository.
pub(crate) fn installed(instance: &Instance, record: Option<&str>) -> bool {
    record.is_some_and(|text| record::repository(text).as_deref() == Ok(&instance.repository))
}

/// Rejects installing `missing` together when a package, as the feed
/// publishes it in `packages`, depends on a module the run doesn't install.
///
/// # Errors
///
/// Naming the first module whose dependencies the run leaves out.
pub(crate) fn check(missing: &[Module], packages: &[Package]) -> Result<(), String> {
    missing
        .iter()
        .zip(packages)
        .try_for_each(|(module, package)| {
            require_dependencies(module, &package.dependencies, missing)
        })
}

/// What `set` downloads to install `missing`, whose packages the feed
/// publishes as `packages`.
pub(crate) fn downloads(
    instance: &Instance,
    missing: &[Module],
    packages: &[Package],
) -> Vec<Download> {
    missing
        .iter()
        .zip(packages)
        .map(|(module, package)| Download {
            url: gallery::package_url(&instance.repository_uri, &module.name, &module.version),
            file: format!("{}.{}.nupkg", module.name, module.version),
            digest: package.digest.clone(),
        })
        .collect()
}

/// The repository name `set` registers `cache` under.
///
/// # Errors
///
/// When `cache` has no name.
pub(crate) fn repository(cache: &Path) -> Result<String, String> {
    /* The cache's unique name keeps this run's repository apart from any
     * other run's, including one a killed run left registered. */
    cache
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .ok_or_else(|| "the cache has no name".to_owned())
}

/// Rejects `after`, the modules still missing once `set` installed, unless
/// there are none.
///
/// # Errors
///
/// Naming each module left out.
pub(crate) fn verify(after: &[Module]) -> Result<(), String> {
    if after.is_empty() {
        return Ok(());
    }
    let names: Vec<String> = after
        .iter()
        .map(|module| format!("{} {}", module.name, module.version))
        .collect();
    Err(format!(
        "Install-PSResource left {} uninstalled",
        names.join(", ")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::{entry, instance, module, record};

    fn package(dependencies: &[&str]) -> Package {
        gallery::package(&entry(dependencies)).expect("a package")
    }

    #[test]
    fn settles_a_module_recorded_from_the_instance_s_repository() {
        let instance = instance(&["tool"]);
        assert!(installed(&instance, Some(&record("PSGallery"))));
    }

    #[test]
    fn unsettles_a_module_recorded_from_another_repository() {
        let instance = instance(&["tool"]);
        assert!(!installed(&instance, Some(&record("dsc-ps-module-42"))));
    }

    #[test]
    fn unsettles_a_module_without_a_record() {
        assert!(!installed(&instance(&["tool"]), None));
    }

    #[test]
    fn accepts_packages_whose_dependencies_install_with_them() {
        let missing = [module("tool"), module("base")];
        let packages = [package(&["base"]), package(&[])];
        assert_eq!(check(&missing, &packages), Ok(()));
    }

    #[test]
    fn rejects_a_package_depending_on_a_module_the_run_leaves_out() {
        let missing = [module("tool")];
        assert!(check(&missing, &[package(&["base"])]).is_err());
    }

    #[test]
    fn downloads_each_package_from_the_instance_s_feed() {
        let missing = [module("tool")];
        let downloads = downloads(&instance(&["tool"]), &missing, &[package(&[])]);
        assert_eq!(
            downloads[0].url,
            "https://www.powershellgallery.com/api/v2/package/tool/1.0.0"
        );
    }

    #[test]
    fn names_each_download_as_a_local_repository_lists_it() {
        let missing = [module("tool")];
        let downloads = downloads(&instance(&["tool"]), &missing, &[package(&[])]);
        assert_eq!(downloads[0].file, "tool.1.0.0.nupkg");
    }

    #[test]
    fn checks_each_download_against_the_feed_s_digest() {
        let missing = [module("tool")];
        let downloads = downloads(&instance(&["tool"]), &missing, &[package(&[])]);
        assert_eq!(downloads[0].digest, Digest::Sha512("aa".to_owned()));
    }

    #[test]
    fn names_the_repository_after_the_cache() {
        assert_eq!(
            repository(Path::new("/tmp/dsc-ps-module-42")),
            Ok("dsc-ps-module-42".to_owned())
        );
    }

    #[test]
    fn accepts_an_install_leaving_nothing_missing() {
        assert_eq!(verify(&[]), Ok(()));
    }

    #[test]
    fn rejects_an_install_leaving_a_module_missing() {
        assert_eq!(
            verify(&[module("tool")]),
            Err("Install-PSResource left tool 1.0.0 uninstalled".to_owned())
        );
    }
}
