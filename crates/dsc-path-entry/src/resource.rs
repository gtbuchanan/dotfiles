//! The `Dotfiles.Windows/PathEntry` resource's shell: it reads the variable
//! `plan` decides from, and writes what the plan picks, all through
//! `Effects`.

use crate::effects::Effects;
use crate::in_desired_state;
use crate::instance::Instance;
use crate::plan;
use dotfiles_dsc_resource::{Manifest, Resource};
use dotfiles_win_env::Error;

/// The resource: one entry of a PATH-like variable, as `Instance` describes,
/// reaching the variable through `effects`.
pub struct PathEntry<E> {
    effects: E,
}

impl<E: Effects> PathEntry<E> {
    /// The resource, acting through `effects`.
    pub fn new(effects: E) -> Self {
        Self { effects }
    }

    /// The entries of `instance`'s variable now.
    fn read(&self, instance: &Instance) -> Result<Vec<String>, Error> {
        self.effects.read(instance.scope, &instance.variable)
    }

    fn expand(&self) -> impl Fn(&str) -> String {
        |entry| self.effects.expand(entry)
    }
}

impl<E: Effects> Manifest for PathEntry<E> {
    const TYPE: &'static str = "Dotfiles.Windows/PathEntry";
    const DESCRIPTION: &'static str = "One entry of a user or machine PATH-like variable: present, and ahead of another entry when one is named. It leaves every other entry where it is.";
    const HANDLES_EXIST: bool = true;
    const IMPLEMENTS_PRETEST: bool = true;
}

impl<E: Effects> Resource for PathEntry<E> {
    type Instance = Instance;
    type Error = Error;

    fn get(&self, instance: &Instance) -> Result<Instance, Error> {
        let entries = self.read(instance)?;
        Ok(plan::report(instance, &entries, self.expand(), None))
    }

    fn test(&self, instance: &Instance) -> Result<Instance, Error> {
        let entries = self.read(instance)?;
        let settled = in_desired_state(&entries, &instance.desired(), self.expand());
        Ok(plan::report(
            instance,
            &entries,
            self.expand(),
            Some(settled),
        ))
    }

    fn set(&self, instance: &Instance) -> Result<Instance, Error> {
        if let Some(entries) = plan::rewrite(instance, &self.read(instance)?, self.expand()) {
            self.effects
                .write(instance.scope, &instance.variable, &entries)?;
        }
        let entries = self.read(instance)?;
        Ok(plan::report(instance, &entries, self.expand(), None))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instance::fixtures::instance;
    use dotfiles_dsc_resource::InDesiredState;
    use dotfiles_win_env::Scope;
    use serde_json::json;
    use std::cell::{Cell, RefCell};

    /// Effects holding one variable as `entries`, counting writes to it.
    struct Fake {
        entries: RefCell<Vec<String>>,
        writes: Cell<usize>,
    }

    impl Fake {
        fn holding(entries: &[&str]) -> Self {
            Self {
                entries: RefCell::new(entries.iter().map(|&entry| entry.to_owned()).collect()),
                writes: Cell::new(0),
            }
        }
    }

    impl Effects for &Fake {
        fn read(&self, _scope: Scope, _name: &str) -> Result<Vec<String>, Error> {
            Ok(self.entries.borrow().clone())
        }

        fn write(&self, _scope: Scope, _name: &str, entries: &[String]) -> Result<(), Error> {
            self.writes.set(self.writes.get() + 1);
            *self.entries.borrow_mut() = entries.to_vec();
            Ok(())
        }

        fn expand(&self, entry: &str) -> String {
            entry.replace("%HOME%", r"C:\me")
        }
    }

    #[test]
    fn sets_nothing_when_the_variable_satisfies_the_instance() {
        let fake = Fake::holding(&[r"C:\wrappers"]);
        let _ = PathEntry::new(&fake).set(&instance(&json!({})));
        assert_eq!(fake.writes.get(), 0);
    }

    #[test]
    fn writes_a_missing_entry_into_the_variable() {
        let fake = Fake::holding(&[r"C:\a"]);
        let _ = PathEntry::new(&fake).set(&instance(&json!({})));
        assert_eq!(*fake.entries.borrow(), [r"C:\a", r"C:\wrappers"]);
    }

    #[test]
    fn reports_the_entry_present_once_set() {
        let fake = Fake::holding(&[r"C:\a"]);
        let actual = PathEntry::new(&fake).set(&instance(&json!({})));
        assert_eq!(actual.ok().map(|state| state.exist.0), Some(true));
    }

    #[test]
    fn tests_an_entry_through_the_variables_it_names() {
        let fake = Fake::holding(&[r"C:\me\wrappers"]);
        let actual = PathEntry::new(&fake).test(&instance(&json!({"entry": r"%HOME%\wrappers"})));
        assert_eq!(
            actual.ok().map(|state| state.in_desired_state),
            Some(Some(InDesiredState(true)))
        );
    }
}
