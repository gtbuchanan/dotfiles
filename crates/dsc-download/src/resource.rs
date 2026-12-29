//! The `Dotfiles/Download` resource's shell: it gathers what `plan` decides
//! from, fetches the sums file only when the plan needs it, and carries out
//! what the plan decides, all through `Effects`.

use crate::effects::Effects;
use crate::error::Error;
use crate::event::Event;
use crate::instance::Instance;
use crate::plan::{self, Action, Facts, Need};
use crate::record;
use dotfiles_dsc_resource::{Manifest, Resource};
use std::fs;

/// The resource: one download installed into a directory, as `Instance`
/// describes, reaching outside the process through `effects`.
pub struct Download<E> {
    effects: E,
}

impl<E: Effects> Download<E> {
    /// The resource, acting through `effects`.
    pub fn new(effects: E) -> Self {
        Self { effects }
    }

    /// The sums file's text when `need` asks for it.
    ///
    /// # Errors
    ///
    /// When it can't be fetched.
    fn sums(&self, need: Need) -> Result<Option<String>, Error> {
        match need {
            Need::Nothing => Ok(None),
            Need::Sums(url) => self.effects.sums(&url).map(Some),
        }
    }

    /// Carries out `action` on `instance`'s install.
    ///
    /// # Errors
    ///
    /// When the install or the removal fails.
    fn act(&self, instance: &Instance, action: Action) -> Result<(), Error> {
        match action {
            Action::Keep => Ok(()),
            Action::Install { digest, record } => {
                self.effects.report(Event::Downloading {
                    url: instance.url.clone(),
                });
                self.effects.install(
                    &instance.path,
                    &instance.url,
                    &digest,
                    &instance.unpack()?,
                    &record.render()?,
                )
            }
            Action::Remove => fs::remove_dir_all(&instance.path)
                .map_err(|source| Error::InstallUndeletable { source }),
        }
    }
}

/// What the plan decides about `instance` from.
///
/// # Errors
///
/// When the instance can't be applied.
fn facts(instance: &Instance) -> Result<Facts<'_>, Error> {
    instance.validate()?;
    Ok(Facts {
        instance,
        installed: record::read(&instance.path),
    })
}

/// `instance` as its directory records it now, and whether that is its
/// desired state when known.
fn state(instance: &Instance, in_desired_state: Option<bool>) -> Instance {
    let digest = record::read(&instance.path).map(|record| record.digest);
    instance.actual(digest, in_desired_state)
}

impl<E: Effects> Resource for Download<E> {
    type Instance = Instance;
    type Error = Error;

    fn get(&self, instance: &Instance) -> Result<Instance, Error> {
        Ok(state(instance, None))
    }

    fn test(&self, instance: &Instance) -> Result<Instance, Error> {
        let facts = facts(instance)?;
        Ok(state(instance, Some(plan::in_desired_state(&facts))))
    }

    fn set(&self, instance: &Instance) -> Result<Instance, Error> {
        let facts = facts(instance)?;
        let sums = self.sums(plan::need(&facts)?)?;
        self.act(instance, plan::decide(&facts, sums.as_deref())?)?;
        Ok(state(instance, None))
    }
}

impl<E: Effects> Manifest for Download<E> {
    const TYPE: &'static str = "Dotfiles/Download";
    const DESCRIPTION: &'static str = "A download from any URL, checked against a sha256 given or published in a sums file, and installed into a directory: extracted when it is an archive, or as an executable. Files a new download replaces are renamed aside, so it updates a program that is running.";
    const HANDLES_EXIST: bool = true;
    const IMPLEMENTS_PRETEST: bool = true;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instance::fixtures::{URL, instance};
    use crate::record::Record;
    use dotfiles_dsc_install::unpack::Unpack;
    use serde_json::{Value, json};
    use std::cell::{Cell, RefCell};
    use std::path::Path;
    use tempfile::TempDir;

    /// Effects that serve `sums` as the sums file and record each install's
    /// digest, writing its record where the real install would.
    struct Fake {
        sums: String,
        fetched: Cell<usize>,
        installs: RefCell<Vec<String>>,
        events: RefCell<Vec<Event>>,
    }

    impl Fake {
        /// Effects whose sums file publishes `digest` for the download.
        fn publishing(digest: &str) -> Self {
            Self {
                sums: format!("{digest}  tool.tar.gz\n"),
                fetched: Cell::new(0),
                installs: RefCell::new(Vec::new()),
                events: RefCell::new(Vec::new()),
            }
        }
    }

    impl Effects for &Fake {
        fn sums(&self, _url: &str) -> Result<String, Error> {
            self.fetched.set(self.fetched.get() + 1);
            Ok(self.sums.clone())
        }

        fn install(
            &self,
            path: &Path,
            _url: &str,
            digest: &str,
            _unpack: &Unpack,
            record: &str,
        ) -> Result<(), Error> {
            self.installs.borrow_mut().push(digest.to_owned());
            fs::create_dir_all(path).expect("the install directory");
            fs::write(path.join(record::STAMP), record).expect("the record");
            Ok(())
        }

        fn report(&self, event: Event) {
            self.events.borrow_mut().push(event);
        }
    }

    /// An instance installing into `dir`/tool from a sums file, with `extra`
    /// properties.
    fn at(dir: &TempDir, extra: &Value) -> Instance {
        let mut properties = json!({"checksums": "https://example.test/v1/checksums.txt"});
        if let (Some(properties), Some(extra)) = (properties.as_object_mut(), extra.as_object()) {
            properties.extend(extra.clone());
        }
        instance(&dir.path().join("tool"), &properties)
    }

    /// Records an install of `URL` with `digest` in `dir`/tool.
    fn installed(dir: &TempDir, digest: &str) {
        let path = dir.path().join("tool");
        fs::create_dir_all(&path).expect("the install directory");
        let record = Record {
            url: URL.to_owned(),
            digest: digest.to_owned(),
        };
        fs::write(
            path.join(record::STAMP),
            record.render().expect("the record"),
        )
        .expect("the record file");
    }

    #[test]
    fn fetches_no_sums_file_to_set_a_current_install() {
        let dir = tempfile::tempdir().expect("a temp directory");
        installed(&dir, "aa");
        let fake = Fake::publishing("bb");
        let _ = Download::new(&fake).set(&at(&dir, &json!({})));
        assert_eq!(fake.fetched.get(), 0);
    }

    #[test]
    fn installs_the_download_at_the_sha256_the_sums_file_publishes() {
        let dir = tempfile::tempdir().expect("a temp directory");
        let fake = Fake::publishing("aa");
        let _ = Download::new(&fake).set(&at(&dir, &json!({})));
        assert_eq!(*fake.installs.borrow(), ["aa"]);
    }

    #[test]
    fn reports_the_download_it_installed() {
        let dir = tempfile::tempdir().expect("a temp directory");
        let fake = Fake::publishing("aa");
        let actual = Download::new(&fake).set(&at(&dir, &json!({})));
        assert_eq!(actual.expect("a state").digest.as_deref(), Some("aa"));
    }

    #[test]
    fn reports_downloading_what_it_installs() {
        let dir = tempfile::tempdir().expect("a temp directory");
        let fake = Fake::publishing("aa");
        let _ = Download::new(&fake).set(&at(&dir, &json!({})));
        assert_eq!(
            *fake.events.borrow(),
            [Event::Downloading {
                url: URL.to_owned()
            }]
        );
    }

    #[test]
    fn reports_nothing_to_set_a_current_install() {
        let dir = tempfile::tempdir().expect("a temp directory");
        installed(&dir, "aa");
        let fake = Fake::publishing("aa");
        let _ = Download::new(&fake).set(&at(&dir, &json!({})));
        assert!(fake.events.borrow().is_empty());
    }

    #[test]
    fn removes_an_unwanted_install() {
        let dir = tempfile::tempdir().expect("a temp directory");
        installed(&dir, "aa");
        let fake = Fake::publishing("aa");
        let _ = Download::new(&fake).set(&at(&dir, &json!({"_exist": false})));
        assert!(!dir.path().join("tool").exists());
    }

    #[test]
    fn refuses_to_test_an_instance_giving_both_sha256_and_checksums() {
        let dir = tempfile::tempdir().expect("a temp directory");
        let fake = Fake::publishing("aa");
        let actual = Download::new(&fake).test(&at(&dir, &json!({"sha256": "aa"})));
        assert!(matches!(actual, Err(Error::NotExactlyOneSource)));
    }
}
