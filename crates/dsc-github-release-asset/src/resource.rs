//! The `Dotfiles/GitHubReleaseAsset` resource's shell: it gathers what
//! `plan` decides from, asks GitHub only when the plan needs it to, and
//! carries out what the plan decides, all through `Effects`.

use crate::effects::Effects;
use crate::error::Error;
use crate::event::Event;
use crate::instance::Instance;
use crate::plan::{self, Action, Facts, Need, Operation};
use crate::record;
use crate::release::{self, Asset};
use dotfiles_dsc_resource::{Manifest, Resource};
use std::fs;

/// The resource: one release asset extracted into a directory, as `Instance`
/// describes, reaching outside the process through `effects`.
pub struct GitHubReleaseAsset<E> {
    effects: E,
}

impl<E: Effects> GitHubReleaseAsset<E> {
    /// The resource, acting through `effects`.
    pub fn new(effects: E) -> Self {
        Self { effects }
    }

    /// What the plan decides about `instance` from.
    ///
    /// # Errors
    ///
    /// When the instance's `checkEvery` or unpacking properties are invalid.
    fn facts<'a>(&self, instance: &'a Instance) -> Result<Facts<'a>, Error> {
        instance.unpack()?;
        Ok(Facts {
            instance,
            installed: record::read(&instance.path),
            present: instance.path.exists(),
            now: self.effects.now(),
            check_every: instance.check_every()?,
        })
    }

    /// The asset GitHub serves now for `instance` when `need` asks for it,
    /// or none when it doesn't or GitHub can't be reached.
    ///
    /// # Errors
    ///
    /// When GitHub serves a build other than the one pinned, among the
    /// reasons `release::asset` gives.
    fn latest(&self, instance: &Instance, need: &Need) -> Result<Option<Asset>, Error> {
        if *need == Need::Nothing {
            return Ok(None);
        }
        match self.effects.release(&instance.repo, &instance.tag) {
            Ok(json) => release::asset(&json, &instance.asset, instance.immutability())
                .and_then(|asset| release::verified(asset, instance.pinned()))
                .map(Some),
            Err(error) => {
                self.effects.report(Event::Unreachable { error });
                Ok(None)
            }
        }
    }

    /// Carries out `action` on `instance`'s install.
    ///
    /// # Errors
    ///
    /// When the install, the record or the removal fails.
    fn act(&self, instance: &Instance, action: Action) -> Result<(), Error> {
        match action {
            Action::Keep => Ok(()),
            Action::Install { asset, record } => {
                self.effects.report(Event::Downloading {
                    repo: instance.repo.clone(),
                    tag: instance.tag.clone(),
                    asset: instance.asset.clone(),
                });
                self.effects.install(
                    &instance.path,
                    &asset,
                    &instance.unpack()?,
                    &record.render()?,
                )
            }
            Action::Confirm(record) => record::write(&instance.path, &record),
            Action::Remove => fs::remove_dir_all(&instance.path)
                .map_err(|source| Error::InstallUndeletable { source }),
        }
    }
}

/// `instance` as its directory records it now, and whether that is its
/// desired state when known.
fn state(instance: &Instance, in_desired_state: Option<bool>) -> Instance {
    let digest = record::read(&instance.path).map(|record| record.digest);
    instance.actual(digest, in_desired_state)
}

impl<E: Effects> Resource for GitHubReleaseAsset<E> {
    type Instance = Instance;
    type Error = Error;

    fn get(&self, instance: &Instance) -> Result<Instance, Error> {
        Ok(state(instance, None))
    }

    fn test(&self, instance: &Instance) -> Result<Instance, Error> {
        let facts = self.facts(instance)?;
        let latest = self.latest(instance, &plan::need(&facts, Operation::Test))?;
        let in_desired_state = plan::in_desired_state(&facts, latest.as_ref());
        Ok(state(instance, Some(in_desired_state)))
    }

    fn set(&self, instance: &Instance) -> Result<Instance, Error> {
        let facts = self.facts(instance)?;
        let latest = self.latest(instance, &plan::need(&facts, Operation::Set))?;
        self.act(instance, plan::decide(&facts, latest)?)?;
        Ok(state(instance, None))
    }
}

impl<E: Effects> Manifest for GitHubReleaseAsset<E> {
    const TYPE: &'static str = "Dotfiles/GitHubReleaseAsset";
    const DESCRIPTION: &'static str = "A GitHub release asset's archive, extracted into a directory at the build GitHub currently serves under its tag. Files the new build replaces are renamed aside, so it updates a program that is running.";
    const HANDLES_EXIST: bool = true;
    const IMPLEMENTS_PRETEST: bool = true;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instance::fixtures::instance;
    use crate::record::Record;
    use dotfiles_dsc_install::unpack::Unpack;
    use serde_json::{Value, json};
    use std::cell::{Cell, RefCell};
    use std::path::Path;
    use std::time::{Duration, SystemTime};
    use tempfile::TempDir;

    const NOW: u64 = 1_000_000;

    /// Effects that answer the releases API with `release` and record each
    /// install, writing its record where the real install would.
    struct Fake {
        /// The release JSON GitHub serves, or none when it can't be reached.
        release: Option<String>,
        asked: Cell<usize>,
        installs: RefCell<Vec<String>>,
        events: RefCell<Vec<Event>>,
    }

    impl Fake {
        /// Effects whose release serves `digest`.
        fn serving(digest: &str, immutable: bool) -> Self {
            let release = json!({
                "immutable": immutable,
                "assets": [{
                    "name": "tool.tar.gz",
                    "browser_download_url": format!("https://example.test/{digest}"),
                    "digest": format!("sha256:{digest}"),
                }],
            });
            Self {
                release: Some(release.to_string()),
                asked: Cell::new(0),
                installs: RefCell::new(Vec::new()),
                events: RefCell::new(Vec::new()),
            }
        }
    }

    impl Effects for &Fake {
        fn release(&self, repo: &str, tag: &str) -> Result<String, Error> {
            self.asked.set(self.asked.get() + 1);
            self.release
                .clone()
                .ok_or_else(|| Error::ReleaseUnfetchable {
                    repo: repo.to_owned(),
                    tag: tag.to_owned(),
                    source: dotfiles_dsc_install::error::Error::FetchFailed {
                        url: "https://api.github.com".to_owned(),
                        printed: String::new(),
                    },
                })
        }

        fn install(
            &self,
            path: &Path,
            asset: &Asset,
            _unpack: &Unpack,
            record: &str,
        ) -> Result<(), Error> {
            self.installs.borrow_mut().push(asset.url.clone());
            fs::create_dir_all(path).expect("the install directory");
            fs::write(path.join(record::STAMP), record).expect("the record");
            Ok(())
        }

        fn now(&self) -> SystemTime {
            SystemTime::UNIX_EPOCH + Duration::from_secs(NOW)
        }

        fn report(&self, event: Event) {
            self.events.borrow_mut().push(event);
        }
    }

    /// An instance installing into `dir`/tool, with `extra` properties.
    fn at(dir: &TempDir, extra: &Value) -> Instance {
        instance(&dir.path().join("tool"), extra)
    }

    /// Records an install of `digest` from 1.0.0 in `dir`/tool.
    fn installed(dir: &TempDir, digest: &str, immutable: bool, checked: Option<u64>) {
        let path = dir.path().join("tool");
        fs::create_dir_all(&path).expect("the install directory");
        let record = Record {
            digest: digest.to_owned(),
            tag: "1.0.0".to_owned(),
            immutable,
            checked,
        };
        record::write(&path, &record).expect("the record");
    }

    #[test]
    fn tests_without_asking_github_when_the_plan_needs_nothing() {
        let dir = tempfile::tempdir().expect("a temp directory");
        installed(&dir, "aa", true, None);
        let fake = Fake::serving("bb", true);
        let _ = GitHubReleaseAsset::new(&fake).test(&at(&dir, &json!({})));
        assert_eq!(fake.asked.get(), 0);
    }

    #[test]
    fn installs_the_asset_github_serves() {
        let dir = tempfile::tempdir().expect("a temp directory");
        let fake = Fake::serving("aa", true);
        let _ = GitHubReleaseAsset::new(&fake).set(&at(&dir, &json!({})));
        assert_eq!(*fake.installs.borrow(), ["https://example.test/aa"]);
    }

    #[test]
    fn reports_the_build_it_installed() {
        let dir = tempfile::tempdir().expect("a temp directory");
        let fake = Fake::serving("aa", true);
        let actual = GitHubReleaseAsset::new(&fake).set(&at(&dir, &json!({})));
        assert_eq!(actual.expect("a state").digest.as_deref(), Some("aa"));
    }

    #[test]
    fn refuses_a_build_other_than_the_one_pinned() {
        let dir = tempfile::tempdir().expect("a temp directory");
        let fake = Fake::serving("bb", false);
        let actual = GitHubReleaseAsset::new(&fake).set(&at(&dir, &json!({"digest": "aa"})));
        assert!(matches!(actual, Err(Error::PinMismatch { .. })));
    }

    #[test]
    fn reports_downloading_the_asset_it_installs() {
        let dir = tempfile::tempdir().expect("a temp directory");
        let fake = Fake::serving("aa", true);
        let _ = GitHubReleaseAsset::new(&fake).set(&at(&dir, &json!({})));
        assert!(matches!(
            fake.events.borrow().as_slice(),
            [Event::Downloading { repo, tag, asset }]
                if repo == "owner/tool" && tag == "1.0.0" && asset == "tool.tar.gz"
        ));
    }

    #[test]
    fn reports_nothing_when_github_confirms_the_install() {
        let dir = tempfile::tempdir().expect("a temp directory");
        installed(&dir, "aa", false, Some(NOW - 7200));
        let fake = Fake::serving("aa", false);
        let extra = json!({"requireImmutable": false, "checkEvery": "1h"});
        let _ = GitHubReleaseAsset::new(&fake).set(&at(&dir, &extra));
        assert!(fake.events.borrow().is_empty());
    }

    #[test]
    fn reports_github_unreachable() {
        let dir = tempfile::tempdir().expect("a temp directory");
        let fake = Fake {
            release: None,
            ..Fake::serving("aa", true)
        };
        let _ = GitHubReleaseAsset::new(&fake).test(&at(&dir, &json!({})));
        assert!(matches!(
            fake.events.borrow().as_slice(),
            [Event::Unreachable {
                error: Error::ReleaseUnfetchable { repo, tag, .. }
            }] if repo == "owner/tool" && tag == "1.0.0"
        ));
    }

    #[test]
    fn removes_an_unwanted_install() {
        let dir = tempfile::tempdir().expect("a temp directory");
        installed(&dir, "aa", true, None);
        let fake = Fake::serving("aa", true);
        let _ = GitHubReleaseAsset::new(&fake).set(&at(&dir, &json!({"_exist": false})));
        assert!(!dir.path().join("tool").exists());
    }

    #[test]
    fn records_github_confirming_the_install() {
        let dir = tempfile::tempdir().expect("a temp directory");
        installed(&dir, "aa", false, Some(NOW - 7200));
        let fake = Fake::serving("aa", false);
        let extra = json!({"requireImmutable": false, "checkEvery": "1h"});
        let _ = GitHubReleaseAsset::new(&fake).set(&at(&dir, &extra));
        let record = record::read(&dir.path().join("tool")).expect("a record");
        assert_eq!(record.checked, Some(NOW));
    }
}
