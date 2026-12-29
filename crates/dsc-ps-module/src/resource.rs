//! The `Dotfiles/PSModule` resource's shell: it reads the install records
//! `plan` decides from, asks the feed and pwsh through `Effects` only when a
//! module is missing, and rewrites the records the install leaves.

use crate::effects::Effects;
use crate::error::Error;
use crate::gallery;
use crate::instance::Instance;
use crate::plan;
use crate::record;
use crate::wanted::{self, Module, record_path};
use dotfiles_dsc_resource::{Resource, Tested};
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
    ) -> Result<Vec<gallery::Package>, Error> {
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
    fn install(&self, instance: &Instance, root: &Path, missing: &[Module]) -> Result<(), Error> {
        let packages = self.packages(instance, missing)?;
        plan::check(missing, &packages)?;
        let cache = tempfile::Builder::new()
            .prefix("dsc-ps-module-")
            .tempdir()
            .map_err(|source| Error::CacheUncreatable { source })?;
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
                .map_err(|error| match error {
                    Error::InstallStep(source) => Error::PackageUndownloadable {
                        module: module.clone(),
                        source,
                    },
                    error => error,
                })?;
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
fn point(instance: &Instance, path: &Path) -> Result<(), Error> {
    let text = fs::read_to_string(path).map_err(|source| Error::RecordUnreadable {
        path: path.to_owned(),
        source,
    })?;
    let rewritten = record::rewrite(&text, &instance.repository, &instance.repository_uri)?;
    fs::write(path, rewritten).map_err(|source| Error::RecordUnwritable {
        path: path.to_owned(),
        source,
    })
}

impl<E: Effects> Resource for PSModule<E> {
    type Instance = Instance;
    type Error = Error;

    const TYPE: &'static str = "Dotfiles/PSModule";
    const DESCRIPTION: &'static str = "A list of PowerShell modules, each kept installed at a pinned version from a NuGet v2 feed. Missing ones are downloaded, checked against the digest the feed publishes, and installed through Install-PSResource.";
    const HANDLES_EXIST: bool = false;
    const IMPLEMENTS_PRETEST: bool = true;

    fn get(&self, instance: &Instance) -> Result<Instance, Error> {
        Ok(instance.report(observe(instance, &self.effects.root()?)))
    }

    fn test(&self, instance: &Instance) -> Result<Tested<Instance>, Error> {
        let missing = observe(instance, &self.effects.root()?);
        let settled = missing.is_empty();
        Ok(Tested {
            state: instance.report(missing),
            in_desired_state: settled,
        })
    }

    fn set(&self, instance: &Instance) -> Result<Instance, Error> {
        let root = self.effects.root()?;
        let before = observe(instance, &root);
        if before.is_empty() {
            return Ok(instance.report(before));
        }
        self.install(instance, &root, &before)?;
        let after = observe(instance, &root);
        plan::verify(&after)?;
        Ok(instance.report(after))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::{entry, instance, module, record};
    use dotfiles_dsc_install::digest::Digest;
    use std::cell::{Cell, RefCell};
    use std::path::PathBuf;
    use tempfile::TempDir;

    /// Effects whose feed publishes `entry` for every module, and whose
    /// install, when it `records`, writes each module's record from the
    /// run's repository, as `Install-PSResource` does.
    struct Fake {
        root: TempDir,
        entry: String,
        records: bool,
        fetched: Cell<usize>,
        downloaded: Cell<usize>,
        installs: Cell<usize>,
        installed: RefCell<Vec<Module>>,
    }

    impl Fake {
        fn publishing(entry: String) -> Self {
            Self {
                root: tempfile::tempdir().expect("a temp directory"),
                entry,
                records: true,
                fetched: Cell::new(0),
                downloaded: Cell::new(0),
                installs: Cell::new(0),
                installed: RefCell::new(Vec::new()),
            }
        }

        /// Records `module` installed from `repository`.
        fn record(&self, module: &Module, repository: &str) {
            let path = record_path(self.root.path(), module);
            fs::create_dir_all(path.parent().expect("a parent")).expect("the module directory");
            fs::write(path, record(repository)).expect("the record");
        }

        fn recorded(&self, module: &Module) -> Option<String> {
            let text = fs::read_to_string(record_path(self.root.path(), module)).ok()?;
            record::repository(&text).ok()
        }
    }

    impl Effects for &Fake {
        fn root(&self) -> Result<PathBuf, Error> {
            Ok(self.root.path().to_path_buf())
        }

        fn metadata(&self, _url: &str) -> Result<String, Error> {
            self.fetched.set(self.fetched.get() + 1);
            Ok(self.entry.clone())
        }

        fn download(&self, _url: &str, _file: &Path, _digest: &Digest) -> Result<(), Error> {
            self.downloaded.set(self.downloaded.get() + 1);
            Ok(())
        }

        fn install(
            &self,
            _cache: &Path,
            repository: &str,
            modules: &[Module],
        ) -> Result<(), Error> {
            self.installs.set(self.installs.get() + 1);
            self.installed.borrow_mut().extend(modules.iter().cloned());
            if self.records {
                for module in modules {
                    self.record(module, repository);
                }
            }
            Ok(())
        }
    }

    #[test]
    fn installs_nothing_when_every_module_is_installed() {
        let fake = Fake::publishing(entry(&[]));
        fake.record(&module("tool"), "PSGallery");
        let _ = PSModule::new(&fake).set(&instance(&["tool"]));
        assert_eq!(fake.installs.get(), 0);
    }

    #[test]
    fn installs_each_missing_module() {
        let fake = Fake::publishing(entry(&[]));
        fake.record(&module("tool"), "PSGallery");
        let _ = PSModule::new(&fake).set(&instance(&["tool", "other"]));
        assert_eq!(*fake.installed.borrow(), [module("other")]);
    }

    #[test]
    fn points_each_install_record_at_the_instance_s_repository() {
        let fake = Fake::publishing(entry(&[]));
        let _ = PSModule::new(&fake).set(&instance(&["tool"]));
        assert_eq!(fake.recorded(&module("tool")).as_deref(), Some("PSGallery"));
    }

    #[test]
    fn downloads_nothing_when_a_dependency_is_left_out() {
        let fake = Fake::publishing(entry(&["base"]));
        let _ = PSModule::new(&fake).set(&instance(&["tool"]));
        assert_eq!(fake.downloaded.get(), 0);
    }

    #[test]
    fn fails_when_the_install_writes_no_record() {
        let fake = Fake {
            records: false,
            ..Fake::publishing(entry(&[]))
        };
        assert!(matches!(
            PSModule::new(&fake).set(&instance(&["tool"])),
            Err(Error::RecordUnreadable { .. })
        ));
    }

    #[test]
    fn reports_the_modules_missing() {
        let fake = Fake::publishing(entry(&[]));
        fake.record(&module("tool"), "PSGallery");
        let actual = PSModule::new(&fake).get(&instance(&["tool", "other"]));
        assert_eq!(
            actual.expect("a state").missing,
            Some(vec![module("other")])
        );
    }

    #[test]
    fn tests_a_missing_module_as_out_of_state() {
        let fake = Fake::publishing(entry(&[]));
        fake.record(&module("tool"), "PSGallery");
        let in_desired_state = PSModule::new(&fake)
            .test(&instance(&["tool", "other"]))
            .expect("test")
            .in_desired_state;
        assert!(!in_desired_state);
    }

    #[test]
    fn tests_every_module_recorded_as_in_state() {
        let fake = Fake::publishing(entry(&[]));
        fake.record(&module("tool"), "PSGallery");
        let in_desired_state = PSModule::new(&fake)
            .test(&instance(&["tool"]))
            .expect("test")
            .in_desired_state;
        assert!(in_desired_state);
    }
}
