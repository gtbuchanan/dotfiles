//! The `Dotfiles.Windows/VSComponents` resource's shell: it asks vswhere
//! what the installation holds, and runs the installer to change what isn't
//! as asked, all through `Effects`.

use crate::effects::Effects;
use crate::event::Event;
use crate::instance::Instance;
use crate::plan::{self, Observed};
use crate::{Unsettled, modified, modify_args};
use dotfiles_dsc_resource::Resource;

/// The resource: components kept installed or uninstalled in one Visual
/// Studio installation, as `Instance` describes, reaching the installer
/// through `effects`.
pub struct VSComponents<E> {
    effects: E,
}

impl<E: Effects> VSComponents<E> {
    /// The resource, acting through `effects`.
    pub fn new(effects: E) -> Self {
        Self { effects }
    }

    /// The installation's state against `instance` now.
    ///
    /// # Errors
    ///
    /// When vswhere fails, or as `plan::observe`.
    fn observe(&self, instance: &Instance) -> Result<Observed, String> {
        plan::observe(instance, &self.effects.vswhere()?)
    }
}

impl<E: Effects> Resource for VSComponents<E> {
    type Instance = Instance;

    fn get(&self, instance: &Instance) -> Result<Instance, String> {
        Ok(instance.report(&self.observe(instance)?.unsettled, None))
    }

    fn test(&self, instance: &Instance) -> Result<Instance, String> {
        let unsettled = self.observe(instance)?.unsettled;
        Ok(instance.report(&unsettled, Some(unsettled.is_settled())))
    }

    fn set(&self, instance: &Instance) -> Result<Instance, String> {
        let before = self.observe(instance)?;
        if before.unsettled.is_settled() {
            return Ok(instance.report(&before.unsettled, None));
        }
        /* Unsettled components mean `observe` found the installation. */
        let path = before.path.ok_or("no installation matches")?;
        self.effects.report(match &before.unsettled {
            Unsettled::Missing(components) => Event::Installing {
                components: components.clone(),
            },
            Unsettled::Present(components) => Event::Uninstalling {
                components: components.clone(),
            },
        });
        let (code, stdout, stderr) = self.effects.setup(&modify_args(&path, &before.unsettled))?;
        if let Some(warning) = plan::notice(&modified(code, &stdout, &stderr)?) {
            self.effects.warn(warning);
        }
        let after = self.observe(instance)?.unsettled;
        plan::verify(&after)?;
        Ok(instance.report(&after, None))
    }
}

#[cfg(test)]
mod tests {
    use super::VSComponents;
    use crate::effects::{Effects, Ran};
    use crate::event::Event;
    use crate::fixtures::{PATH, VC, listing, reported, wanting};
    use dotfiles_dsc_resource::Resource;
    use serde_json::json;
    use std::cell::RefCell;
    use std::collections::VecDeque;

    /// Effects that answer vswhere from a queue of listings, answer every
    /// setup run alike, and record what the resource asked of them.
    struct Fake {
        listings: RefCell<VecDeque<Result<String, String>>>,
        ran: Result<Ran, String>,
        setups: RefCell<Vec<Vec<String>>>,
        warnings: RefCell<Vec<String>>,
        events: RefCell<Vec<Event>>,
    }

    impl Fake {
        /// vswhere answers `listings` in turn; setup exits 0.
        fn listing(listings: &[Result<String, String>]) -> Self {
            Self {
                listings: RefCell::new(listings.iter().cloned().collect()),
                ran: Ok((Some(0), String::new(), String::new())),
                setups: RefCell::new(Vec::new()),
                warnings: RefCell::new(Vec::new()),
                events: RefCell::new(Vec::new()),
            }
        }

        /// As `listing`, with setup answering `ran`.
        fn running(listings: &[Result<String, String>], ran: Result<Ran, String>) -> Self {
            Self {
                ran,
                ..Self::listing(listings)
            }
        }
    }

    impl Effects for &Fake {
        fn vswhere(&self) -> Result<String, String> {
            self.listings
                .borrow_mut()
                .pop_front()
                .expect("a queued listing")
        }

        fn setup(&self, args: &[String]) -> Result<Ran, String> {
            self.setups.borrow_mut().push(args.to_vec());
            self.ran.clone()
        }

        fn report(&self, event: Event) {
            self.events.borrow_mut().push(event);
        }

        fn warn(&self, message: &str) {
            self.warnings.borrow_mut().push(message.to_owned());
        }
    }

    fn exited(code: i32) -> Ran {
        (Some(code), String::new(), String::new())
    }

    #[test]
    fn gets_a_component_vswhere_omits_as_missing() {
        let fake = Fake::listing(&[Ok(listing(&[]))]);
        let got = VSComponents::new(&fake).get(&wanting(&[VC], true));
        assert_eq!(
            got.map(|got| reported(&got)["missing"].clone()),
            Ok(json!([VC]))
        );
    }

    #[test]
    fn fails_a_get_when_vswhere_fails() {
        let fake = Fake::listing(&[Err("vswhere failed: boom".to_owned())]);
        assert_eq!(
            VSComponents::new(&fake)
                .get(&wanting(&[VC], true))
                .map(|got| reported(&got)),
            Err("vswhere failed: boom".to_owned())
        );
    }

    #[test]
    fn tests_installed_components_as_in_their_desired_state() {
        let fake = Fake::listing(&[Ok(listing(&[VC]))]);
        let tested = VSComponents::new(&fake).test(&wanting(&[VC], true));
        assert_eq!(
            tested.map(|tested| reported(&tested)["_inDesiredState"].clone()),
            Ok(json!(true))
        );
    }

    #[test]
    fn tests_a_missing_component_as_out_of_its_desired_state() {
        let fake = Fake::listing(&[Ok(listing(&[]))]);
        let tested = VSComponents::new(&fake).test(&wanting(&[VC], true));
        assert_eq!(
            tested.map(|tested| reported(&tested)["_inDesiredState"].clone()),
            Ok(json!(false))
        );
    }

    #[test]
    fn sets_installed_components_without_running_the_installer() {
        let fake = Fake::listing(&[Ok(listing(&[VC]))]);
        VSComponents::new(&fake)
            .set(&wanting(&[VC], true))
            .expect("set");
        assert!(fake.setups.borrow().is_empty());
    }

    #[test]
    fn adds_a_missing_component_to_the_installation() {
        let fake = Fake::listing(&[Ok(listing(&[])), Ok(listing(&[VC]))]);
        VSComponents::new(&fake)
            .set(&wanting(&[VC], true))
            .expect("set");
        assert_eq!(
            *fake.setups.borrow(),
            [[
                "modify",
                "--installPath",
                PATH,
                "--add",
                VC,
                "--quiet",
                "--norestart"
            ]]
        );
    }

    #[test]
    fn removes_a_present_absent_component_from_the_installation() {
        let fake = Fake::listing(&[Ok(listing(&[VC])), Ok(listing(&[]))]);
        VSComponents::new(&fake)
            .set(&wanting(&[VC], false))
            .expect("set");
        assert_eq!(fake.setups.borrow()[0][3..5], ["--remove", VC]);
    }

    #[test]
    fn reports_the_installation_as_vswhere_lists_it_after_a_set() {
        let fake = Fake::listing(&[Ok(listing(&[])), Ok(listing(&[VC]))]);
        let set = VSComponents::new(&fake).set(&wanting(&[VC], true));
        assert_eq!(
            set.map(|set| reported(&set).get("missing").cloned()),
            Ok(Some(json!([])))
        );
    }

    #[test]
    fn fails_a_set_the_installer_leaves_unsettled() {
        let fake = Fake::listing(&[Ok(listing(&[])), Ok(listing(&[]))]);
        assert_eq!(
            VSComponents::new(&fake)
                .set(&wanting(&[VC], true))
                .map(|set| reported(&set)),
            Err(format!("the Visual Studio installer left {VC} uninstalled"))
        );
    }

    #[test]
    fn fails_a_set_when_the_installer_fails() {
        let fake = Fake::running(&[Ok(listing(&[]))], Ok(exited(1)));
        assert!(
            VSComponents::new(&fake)
                .set(&wanting(&[VC], true))
                .is_err_and(|error| error.contains("failed with exit code 1"))
        );
    }

    #[test]
    fn fails_a_set_when_the_installer_cannot_run() {
        let fake = Fake::running(&[Ok(listing(&[]))], Err("couldn't run setup".to_owned()));
        assert_eq!(
            VSComponents::new(&fake)
                .set(&wanting(&[VC], true))
                .map(|set| reported(&set)),
            Err("couldn't run setup".to_owned())
        );
    }

    #[test]
    fn warns_of_a_restart_the_installer_needs() {
        let fake = Fake::running(&[Ok(listing(&[])), Ok(listing(&[VC]))], Ok(exited(3010)));
        VSComponents::new(&fake)
            .set(&wanting(&[VC], true))
            .expect("set");
        assert_eq!(fake.warnings.borrow().len(), 1);
    }

    #[test]
    fn warns_of_nothing_when_the_installer_is_done() {
        let fake = Fake::listing(&[Ok(listing(&[])), Ok(listing(&[VC]))]);
        VSComponents::new(&fake)
            .set(&wanting(&[VC], true))
            .expect("set");
        assert!(fake.warnings.borrow().is_empty());
    }

    #[test]
    fn reports_installing_the_missing_components() {
        let fake = Fake::listing(&[Ok(listing(&[])), Ok(listing(&[VC]))]);
        VSComponents::new(&fake)
            .set(&wanting(&[VC], true))
            .expect("set");
        assert_eq!(
            *fake.events.borrow(),
            [Event::Installing {
                components: vec![VC.to_owned()]
            }]
        );
    }

    #[test]
    fn reports_uninstalling_the_present_components() {
        let fake = Fake::listing(&[Ok(listing(&[VC])), Ok(listing(&[]))]);
        VSComponents::new(&fake)
            .set(&wanting(&[VC], false))
            .expect("set");
        assert_eq!(
            *fake.events.borrow(),
            [Event::Uninstalling {
                components: vec![VC.to_owned()]
            }]
        );
    }

    #[test]
    fn reports_nothing_when_the_components_are_settled() {
        let fake = Fake::listing(&[Ok(listing(&[VC]))]);
        VSComponents::new(&fake)
            .set(&wanting(&[VC], true))
            .expect("set");
        assert_eq!(*fake.events.borrow(), []);
    }
}
