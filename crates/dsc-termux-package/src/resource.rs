//! The `Dotfiles.Termux/Package` resource's shell: it asks dpkg which
//! packages are missing, and runs the pkg install `plan` picks, all through
//! `Effects`.

use crate::effects::Effects;
use crate::error::Error;
use crate::event::Event;
use crate::instance::Instance;
use crate::plan;
use crate::{installed, missing};
use dotfiles_dsc_resource::{Manifest, Resource};

/// The resource: a list of Termux packages installed, as `Instance`
/// describes, reaching dpkg and pkg through `effects`.
pub struct Package<E> {
    effects: E,
}

impl<E: Effects> Package<E> {
    /// The resource, acting through `effects`.
    pub fn new(effects: E) -> Self {
        Self { effects }
    }

    /// The packages of `instance` that aren't installed.
    ///
    /// # Errors
    ///
    /// When `dpkg-query` can't be run.
    fn missing(&self, instance: &Instance) -> Result<Vec<String>, Error> {
        let printed = self.effects.query(&instance.packages)?;
        let installed = installed(&printed);
        Ok(missing(&instance.packages, &installed))
    }
}

impl<E: Effects> Resource for Package<E> {
    type Instance = Instance;
    type Error = Error;

    fn get(&self, instance: &Instance) -> Result<Instance, Error> {
        Ok(instance.actual(self.missing(instance)?, None))
    }

    fn test(&self, instance: &Instance) -> Result<Instance, Error> {
        let missing = self.missing(instance)?;
        let settled = missing.is_empty();
        Ok(instance.actual(missing, Some(settled)))
    }

    fn set(&self, instance: &Instance) -> Result<Instance, Error> {
        let missing = self.missing(instance)?;
        if let Some(args) = plan::install_args(&missing) {
            self.effects.report(Event::Installing { packages: missing });
            self.effects.pkg(&args)?;
        }
        let left = self.missing(instance)?;
        plan::verify(&left)?;
        Ok(instance.actual(left, None))
    }
}

impl<E: Effects> Manifest for Package<E> {
    const TYPE: &'static str = "Dotfiles.Termux/Package";
    const DESCRIPTION: &'static str =
        "A list of Termux packages, installed through pkg when any is missing.";
    const HANDLES_EXIST: bool = false;
    const IMPLEMENTS_PRETEST: bool = true;
}

#[cfg(test)]
mod tests {
    use super::*;
    use dotfiles_dsc_resource::InDesiredState;
    use std::cell::{Cell, RefCell};
    use std::collections::VecDeque;

    /// Effects that answer each `dpkg-query` with the next of `queries`, the
    /// last one again once they run out, and count pkg runs.
    struct Fake {
        queries: RefCell<VecDeque<String>>,
        pkg_runs: Cell<usize>,
        events: RefCell<Vec<Event>>,
    }

    impl Fake {
        fn answering(queries: &[&str]) -> Self {
            Self {
                queries: RefCell::new(queries.iter().map(|query| (*query).to_owned()).collect()),
                pkg_runs: Cell::new(0),
                events: RefCell::new(Vec::new()),
            }
        }
    }

    impl Effects for &Fake {
        fn query(&self, _packages: &[String]) -> Result<String, Error> {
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

        fn pkg(&self, _args: &[String]) -> Result<(), Error> {
            self.pkg_runs.set(self.pkg_runs.get() + 1);
            Ok(())
        }

        fn report(&self, event: Event) {
            self.events.borrow_mut().push(event);
        }
    }

    fn instance() -> Instance {
        Instance {
            packages: vec!["proot".to_owned()],
            missing: None,
            in_desired_state: None,
        }
    }

    #[test]
    fn sets_nothing_when_every_package_is_installed() {
        let fake = Fake::answering(&["proot\tii \n"]);
        let _ = Package::new(&fake).set(&instance());
        assert_eq!(fake.pkg_runs.get(), 0);
    }

    #[test]
    fn reports_installing_the_missing_packages() {
        let fake = Fake::answering(&["", "proot\tii \n"]);
        let _ = Package::new(&fake).set(&instance());
        assert_eq!(
            *fake.events.borrow(),
            [Event::Installing {
                packages: vec!["proot".to_owned()]
            }]
        );
    }

    #[test]
    fn reports_nothing_when_every_package_is_installed() {
        let fake = Fake::answering(&["proot\tii \n"]);
        let _ = Package::new(&fake).set(&instance());
        assert!(fake.events.borrow().is_empty());
    }

    #[test]
    fn reports_nothing_missing_once_installed() {
        let fake = Fake::answering(&["", "proot\tii \n"]);
        let actual = Package::new(&fake).set(&instance());
        assert_eq!(actual.expect("a state").missing, Some(Vec::new()));
    }

    #[test]
    fn fails_when_the_install_leaves_a_package_missing() {
        let fake = Fake::answering(&[""]);
        assert!(matches!(
            Package::new(&fake).set(&instance()),
            Err(Error::StillMissing { packages }) if packages == ["proot"]
        ));
    }

    #[test]
    fn tests_a_missing_package_as_out_of_state() {
        let fake = Fake::answering(&[""]);
        let actual = Package::new(&fake).test(&instance());
        assert_eq!(
            actual.expect("a state").in_desired_state,
            Some(InDesiredState(false))
        );
    }
}
