//! The `Dotfiles.Termux/Deb` resource's shell: it asks dpkg what `plan`
//! decides from, and runs the apt-get commands the plan picks, all through
//! `Effects`.

use crate::effects::Effects;
use crate::error::Error;
use crate::installed_version;
use crate::instance::Instance;
use crate::plan;
use dotfiles_dsc_resource::{Manifest, Resource};

/// The resource: one package installed from a local `.deb`, as `Instance`
/// describes, reaching dpkg and apt through `effects`.
pub struct Deb<E> {
    effects: E,
}

impl<E: Effects> Deb<E> {
    /// The resource, acting through `effects`.
    pub fn new(effects: E) -> Self {
        Self { effects }
    }

    /// The version of `instance`'s package installed now.
    ///
    /// # Errors
    ///
    /// When `dpkg-query` can't be run.
    fn installed(&self, instance: &Instance) -> Result<Option<String>, Error> {
        let printed = self.effects.query(&instance.package)?;
        Ok(installed_version(&printed))
    }
}

impl<E: Effects> Resource for Deb<E> {
    type Instance = Instance;
    type Error = Error;

    fn get(&self, instance: &Instance) -> Result<Instance, Error> {
        Ok(instance.actual(self.installed(instance)?, None))
    }

    fn test(&self, instance: &Instance) -> Result<Instance, Error> {
        let installed = self.installed(instance)?;
        let in_desired_state = plan::in_desired_state(instance, installed.as_deref());
        Ok(instance.actual(installed, Some(in_desired_state)))
    }

    fn set(&self, instance: &Instance) -> Result<Instance, Error> {
        let before = self.installed(instance)?;
        for args in plan::steps(instance, before.as_deref())? {
            self.effects.apt_get(&args)?;
        }
        let after = self.installed(instance)?;
        plan::verify(instance, after.as_deref())?;
        Ok(instance.actual(after, None))
    }
}

impl<E: Effects> Manifest for Deb<E> {
    const TYPE: &'static str = "Dotfiles.Termux/Deb";
    const DESCRIPTION: &'static str = "One Termux package, installed from a local .deb through apt-get when another version or none is installed.";
    const HANDLES_EXIST: bool = false;
    const IMPLEMENTS_PRETEST: bool = true;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instance::fixtures::instance;
    use dotfiles_dsc_resource::InDesiredState;
    use std::cell::{Cell, RefCell};
    use std::collections::VecDeque;
    use std::ffi::OsString;

    /// Effects that answer each `dpkg-query` with the next of `queries`, the
    /// last one again once they run out, and record each apt-get run.
    struct Fake {
        queries: RefCell<VecDeque<String>>,
        apt_runs: Cell<usize>,
    }

    impl Fake {
        fn answering(queries: &[&str]) -> Self {
            Self {
                queries: RefCell::new(queries.iter().map(|query| (*query).to_owned()).collect()),
                apt_runs: Cell::new(0),
            }
        }
    }

    impl Effects for &Fake {
        fn query(&self, _package: &str) -> Result<String, Error> {
            let mut queries = self.queries.borrow_mut();
            let next = if queries.len() > 1 {
                queries.pop_front()
            } else {
                queries.front().cloned()
            };
            next.ok_or_else(|| Error::ToolUnrunnable {
                tool: "dpkg-query",
                source: std::io::Error::other("no answer"),
            })
        }

        fn apt_get(&self, _args: &[OsString]) -> Result<(), Error> {
            self.apt_runs.set(self.apt_runs.get() + 1);
            Ok(())
        }
    }

    #[test]
    fn sets_nothing_when_the_pin_is_installed() {
        let fake = Fake::answering(&["1.0.0\tii "]);
        let _ = Deb::new(&fake).set(&instance());
        assert_eq!(fake.apt_runs.get(), 0);
    }

    #[test]
    fn reports_the_version_it_installed() {
        let fake = Fake::answering(&["0.9.0\tii ", "1.0.0\tii "]);
        let actual = Deb::new(&fake).set(&instance());
        assert_eq!(actual.expect("a state").installed.as_deref(), Some("1.0.0"));
    }

    #[test]
    fn fails_when_the_install_leaves_another_version() {
        let fake = Fake::answering(&["0.9.0\tii "]);
        assert!(matches!(
            Deb::new(&fake).set(&instance()),
            Err(Error::WrongVersion { .. })
        ));
    }

    #[test]
    fn tests_another_version_as_out_of_state() {
        let fake = Fake::answering(&["0.9.0\tii "]);
        let actual = Deb::new(&fake).test(&instance());
        assert_eq!(
            actual.expect("a state").in_desired_state,
            Some(InDesiredState(false))
        );
    }
}
