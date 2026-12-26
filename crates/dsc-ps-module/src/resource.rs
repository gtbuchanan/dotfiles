//! The `Dotfiles/PSModule` resource's shell: it reads the install records
//! `plan` decides from, asks the feed and pwsh through `Effects` only when a
//! module is missing, and rewrites the records the install leaves.

use crate::effects::Effects;
use crate::gallery;
use crate::instance::Instance;
use crate::plan;
use crate::record;
use crate::wanted::{self, Module, record_path};
use dotfiles_dsc_resource::Resource;
use std::fs;
use std::path::Path;

/// The resource: a list of PowerShell modules at pinned versions, as
/// `Instance` describes, reaching outside the process through `effects`.
pub struct PSModule<E> {
    effects: E,
}

impl<E: Effects> PSModule<E> {
    /// The resource, acting through `effects`.
    pub fn new(effects: E) -> Self {
        Self { effects }
    }

    /// What the feed publishes about each of `missing`.
    ///
    /// # Errors
    ///
    /// When the feed can't be reached or its answer can't be read.
    fn packages(
        &self,
        instance: &Instance,
        missing: &[Module],
    ) -> Result<Vec<gallery::Package>, String> {
        missing
            .iter()
            .map(|module| {
                let url =
                    gallery::metadata_url(&instance.repository_uri, &module.name, &module.version);
                gallery::package(&self.effects.metadata(&url)?)
            })
            .collect()
    }

    /// Downloads and installs `missing`, then points each install record at
    /// the instance's repository.
    ///
    /// # Errors
    ///
    /// When a package can't be fetched, isn't complete without a module the
    /// run leaves out, or fails to install.
    fn install(&self, instance: &Instance, root: &Path, missing: &[Module]) -> Result<(), String> {
        let packages = self.packages(instance, missing)?;
        plan::check(missing, &packages)?;
        let cache = tempfile::Builder::new()
            .prefix("dsc-ps-module-")
            .tempdir()
            .map_err(|error| format!("couldn't make a cache: {error}"))?;
        for (module, download) in missing
            .iter()
            .zip(plan::downloads(instance, missing, &packages))
        {
            self.effects
                .download(
                    &download.url,
                    &cache.path().join(&download.file),
                    &download.digest,
                )
                .map_err(|error| format!("{} {}: {error}", module.name, module.version))?;
        }
        self.effects
            .install(cache.path(), &plan::repository(cache.path())?, missing)?;
        missing
            .iter()
            .try_for_each(|module| point(instance, &record_path(root, module)))
    }
}

/// The modules of `instance` not installed under `root` as it asks.
fn observe(instance: &Instance, root: &Path) -> Vec<Module> {
    wanted::missing(&instance.modules, |module| {
        let record = fs::read_to_string(record_path(root, module)).ok();
        plan::installed(instance, record.as_deref())
    })
}

/// Points the install record at `path` at `instance`'s repository.
///
/// # Errors
///
/// When the record can't be read, rewritten or written.
fn point(instance: &Instance, path: &Path) -> Result<(), String> {
    let text = fs::read_to_string(path)
        .map_err(|error| format!("couldn't read {}: {error}", path.display()))?;
    let rewritten = record::rewrite(&text, &instance.repository, &instance.repository_uri)?;
    fs::write(path, rewritten)
        .map_err(|error| format!("couldn't write {}: {error}", path.display()))
}

impl<E: Effects> Resource for PSModule<E> {
    type Instance = Instance;

    fn get(&self, instance: &Instance) -> Result<Instance, String> {
        Ok(instance.report(observe(instance, &self.effects.root()?), None))
    }

    fn test(&self, instance: &Instance) -> Result<Instance, String> {
        let missing = observe(instance, &self.effects.root()?);
        let settled = missing.is_empty();
        Ok(instance.report(missing, Some(settled)))
    }

    fn set(&self, instance: &Instance) -> Result<Instance, String> {
        let root = self.effects.root()?;
        let before = observe(instance, &root);
        if before.is_empty() {
            return Ok(instance.report(before, None));
        }
        self.install(instance, &root, &before)?;
        let after = observe(instance, &root);
        plan::verify(&after)?;
        Ok(instance.report(after, None))
    }
}
