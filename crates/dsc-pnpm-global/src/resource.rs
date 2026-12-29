//! The `Dotfiles/PnpmGlobal` resource's shell: it asks pnpm what `plan`
//! decides from, and runs the commands the plan picks, all through
//! `Effects`.

use crate::effects::Effects;
use crate::error::Error;
use crate::event::Event;
use crate::instance::Instance;
use crate::plan::{self, Observed};
use crate::wanted::Pinned;
use dotfiles_dsc_resource::{Resource, Tested};

/// The resource: a list of pnpm globals at pinned versions, as `Instance`
/// describes, reaching pnpm through `effects`.
pub struct PnpmGlobal<E> {
    effects: E,
}

impl<E: Effects> PnpmGlobal<E> {
    /// The resource, acting through `effects`.
    pub fn new(effects: E) -> Self {
        Self { effects }
    }

    /// Runs pnpm for `instance` with `args`. Its standard output.
    fn run(&self, instance: &Instance, args: &[String]) -> Result<String, Error> {
        self.effects.pnpm(instance.pnpm_home.as_deref(), args)
    }

    /// What pnpm holds now, against what `instance` asks for.
    ///
    /// # Errors
    ///
    /// When the instance can't be applied, or pnpm fails or answers what
    /// can't be read.
    fn observe(&self, instance: &Instance) -> Result<Observed, Error> {
        let wanted = plan::wanted(instance)?;
        let listing = self.run(instance, &plan::list_args())?;
        let held = match instance.config {
            None => None,
            Some(_) => Some(self.run(instance, &plan::config_args())?),
        };
        plan::observe(instance, &wanted, &listing, held.as_deref())
    }
}

impl<E: Effects> Resource for PnpmGlobal<E> {
    type Instance = Instance;
    type Error = Error;

    const TYPE: &'static str = "Dotfiles/PnpmGlobal";
    const DESCRIPTION: &'static str = "A list of pnpm global packages, installed at pinned versions through pnpm add -g when any is missing or at another version, or, where _exist is false, removed through pnpm remove -g when any is installed.";
    const HANDLES_EXIST: bool = true;
    const IMPLEMENTS_PRETEST: bool = true;

    fn get(&self, instance: &Instance) -> Result<Instance, Error> {
        Ok(plan::report(instance, &self.observe(instance)?))
    }

    fn test(&self, instance: &Instance) -> Result<Tested<Instance>, Error> {
        let observed = self.observe(instance)?;
        Ok(Tested {
            state: plan::report(instance, &observed),
            in_desired_state: observed.settled(),
        })
    }

    fn set(&self, instance: &Instance) -> Result<Instance, Error> {
        let before = self.observe(instance)?;
        if before.settled() {
            return Ok(plan::report(instance, &before));
        }
        if !before.outdated.is_empty() {
            self.effects.report(Event::Installing {
                packages: before.outdated.iter().map(Pinned::spec).collect(),
            });
        }
        for args in plan::steps(instance, &before) {
            self.run(instance, &args)?;
        }
        let after = self.observe(instance)?;
        plan::verify(&after)?;
        Ok(plan::report(instance, &after))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instance::fixtures::{instance, listing};
    use serde_json::json;
    use std::cell::RefCell;
    use std::collections::VecDeque;

    /// Effects that answer each `pnpm ls` with the next of `listings`, the
    /// last one again once they run out, and record every run.
    struct Fake {
        listings: RefCell<VecDeque<String>>,
        runs: RefCell<Vec<(Option<String>, Vec<String>)>>,
        events: RefCell<Vec<Event>>,
    }

    impl Fake {
        fn listing(listings: &[String]) -> Self {
            Self {
                listings: RefCell::new(listings.iter().cloned().collect()),
                runs: RefCell::new(Vec::new()),
                events: RefCell::new(Vec::new()),
            }
        }

        /// The first argument of each run, in order.
        fn commands(&self) -> Vec<String> {
            self.runs
                .borrow()
                .iter()
                .map(|(_, args)| args[0].clone())
                .collect()
        }
    }

    impl Effects for &Fake {
        fn pnpm(&self, home: Option<&str>, args: &[String]) -> Result<String, Error> {
            self.runs
                .borrow_mut()
                .push((home.map(str::to_owned), args.to_vec()));
            match args[0].as_str() {
                "ls" => {
                    let mut listings = self.listings.borrow_mut();
                    let next = if listings.len() > 1 {
                        listings.pop_front()
                    } else {
                        listings.front().cloned()
                    };
                    next.ok_or_else(|| Error::PnpmFailed {
                        args: args.to_vec(),
                        printed: "no listing".to_owned(),
                    })
                }
                "config" => Ok("{}".to_owned()),
                _ => Ok(String::new()),
            }
        }

        fn report(&self, event: Event) {
            self.events.borrow_mut().push(event);
        }
    }

    #[test]
    fn tests_by_listing_alone() {
        let fake = Fake::listing(&[listing(&[("tool", "0.9.0")])]);
        let _ = PnpmGlobal::new(&fake).test(&instance(&json!({})));
        assert_eq!(fake.commands(), ["ls"]);
    }

    #[test]
    fn reads_the_config_for_an_instance_giving_one() {
        let fake = Fake::listing(&[listing(&[("tool", "1.0.0")])]);
        let _ = PnpmGlobal::new(&fake).test(&instance(&json!({"config": {}})));
        assert_eq!(fake.commands(), ["ls", "config"]);
    }

    #[test]
    fn sets_nothing_when_pnpm_holds_the_instance() {
        let fake = Fake::listing(&[listing(&[("tool", "1.0.0")])]);
        let _ = PnpmGlobal::new(&fake).set(&instance(&json!({})));
        assert_eq!(fake.commands(), ["ls"]);
    }

    #[test]
    fn installs_an_outdated_package_then_lists_again() {
        let fake = Fake::listing(&[listing(&[("tool", "0.9.0")]), listing(&[("tool", "1.0.0")])]);
        let _ = PnpmGlobal::new(&fake).set(&instance(&json!({})));
        assert_eq!(fake.commands(), ["ls", "add", "ls"]);
    }

    #[test]
    fn reports_installing_the_outdated_packages() {
        let fake = Fake::listing(&[listing(&[("tool", "0.9.0")]), listing(&[("tool", "1.0.0")])]);
        let _ = PnpmGlobal::new(&fake).set(&instance(&json!({})));
        assert_eq!(
            *fake.events.borrow(),
            [Event::Installing {
                packages: vec!["tool@1.0.0".to_owned()]
            }]
        );
    }

    #[test]
    fn reports_nothing_when_removing_alone() {
        let fake = Fake::listing(&[listing(&[("tool", "1.0.0")]), listing(&[])]);
        let _ = PnpmGlobal::new(&fake).set(&crate::instance::fixtures::unwanted());
        assert!(fake.events.borrow().is_empty());
    }

    #[test]
    fn fails_when_the_install_leaves_a_package_outdated() {
        let fake = Fake::listing(&[listing(&[("tool", "0.9.0")])]);
        let actual = PnpmGlobal::new(&fake).set(&instance(&json!({})));
        assert!(matches!(actual, Err(Error::AddLeftOffPin { names }) if names == ["tool"]));
    }

    #[test]
    fn runs_pnpm_with_the_instance_s_home() {
        let fake = Fake::listing(&[listing(&[("tool", "1.0.0")])]);
        let _ = PnpmGlobal::new(&fake).get(&instance(&json!({"pnpmHome": "/h"})));
        assert_eq!(fake.runs.borrow()[0].0.as_deref(), Some("/h"));
    }
}
