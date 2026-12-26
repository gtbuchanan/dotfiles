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
