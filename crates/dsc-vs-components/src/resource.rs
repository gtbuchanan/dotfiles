//! The `Dotfiles.Windows/VSComponents` resource's shell: it asks vswhere
//! what the installation holds, and runs the installer to change what isn't
//! as asked, all through `Effects`.

use crate::effects::Effects;
use crate::error::Error;
use crate::event::Event;
use crate::instance::Instance;
use crate::plan::{self, Observed};
use crate::{Unsettled, modified, modify_args};
use dotfiles_dsc_resource::{Manifest, Resource};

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
    fn observe(&self, instance: &Instance) -> Result<Observed, Error> {
        let printed = self.effects.vswhere()?;
        plan::observe(instance, &printed)
    }
}

impl<E: Effects> Manifest for VSComponents<E> {
    const TYPE: &'static str = "Dotfiles.Windows/VSComponents";
    const DESCRIPTION: &'static str = "A list of components in one Visual Studio installation, added through one quiet installer run when any is missing, or, where _exist is false, removed through one when any is installed. It never installs Visual Studio itself.";
    const HANDLES_EXIST: bool = true;
    const IMPLEMENTS_PRETEST: bool = true;
}

impl<E: Effects> Resource for VSComponents<E> {
    type Instance = Instance;
    type Error = Error;

    fn get(&self, instance: &Instance) -> Result<Instance, Error> {
        Ok(instance.report(&self.observe(instance)?.unsettled, None))
    }

    fn test(&self, instance: &Instance) -> Result<Instance, Error> {
        let unsettled = self.observe(instance)?.unsettled;
        Ok(instance.report(&unsettled, Some(unsettled.is_settled())))
    }

    fn set(&self, instance: &Instance) -> Result<Instance, Error> {
        let before = self.observe(instance)?;
        if before.unsettled.is_settled() {
            return Ok(instance.report(&before.unsettled, None));
        }
        /* Unsettled components mean `observe` found the installation. */
        let path = before.path.ok_or_else(|| Error::NotInstalled {
            product: instance.product_id.clone(),
            channel: instance.channel_id.clone(),
        })?;
        self.effects.report(match &before.unsettled {
            Unsettled::Missing(components) => Event::Installing {
                components: components.clone(),
            },
            Unsettled::Present(components) => Event::Uninstalling {
                components: components.clone(),
            },
        });
        let (code, stdout, stderr) = self.effects.setup(&modify_args(&path, &before.unsettled))?;
        if let Some(event) = plan::notice(&modified(code, &stdout, &stderr)?) {
            self.effects.report(event);
        }
        let after = self.observe(instance)?.unsettled;
        let reported = instance.report(&after, None);
        plan::verify(after)?;
        Ok(reported)
    }
}

#[cfg(test)]
mod tests {
    use super::VSComponents;
    use crate::Unsettled;
    use crate::effects::{Effects, Ran};
    use crate::error::Error;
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
        events: RefCell<Vec<Event>>,
    }

    impl Fake {
        /// vswhere answers `listings` in turn; setup exits 0.
        fn listing(listings: &[Result<String, String>]) -> Self {
            Self {
                listings: RefCell::new(listings.iter().cloned().collect()),
                ran: Ok((Some(0), String::new(), String::new())),
                setups: RefCell::new(Vec::new()),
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
        fn vswhere(&self) -> Result<String, Error> {
            self.listings
                .borrow_mut()
                .pop_front()
                .expect("a queued listing")
                .map_err(|printed| Error::VswhereFailed { printed })
        }

        fn setup(&self, args: &[String]) -> Result<Ran, Error> {
            self.setups.borrow_mut().push(args.to_vec());
            self.ran.clone().map_err(|error| Error::ToolUnrunnable {
                tool: "setup",
                source: std::io::Error::other(error),
            })
        }

        fn report(&self, event: Event) {
            self.events.borrow_mut().push(event);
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
            got.map(|got| reported(&got)["missing"].clone()).ok(),
            Some(json!([VC]))
        );
    }

    #[test]
    fn fails_a_get_when_vswhere_fails() {
        let fake = Fake::listing(&[Err("boom".to_owned())]);
        assert!(matches!(
            VSComponents::new(&fake).get(&wanting(&[VC], true)),
            Err(Error::VswhereFailed { printed }) if printed == "boom"
        ));
    }

    #[test]
    fn tests_installed_components_as_in_their_desired_state() {
        let fake = Fake::listing(&[Ok(listing(&[VC]))]);
        let tested = VSComponents::new(&fake).test(&wanting(&[VC], true));
        assert_eq!(
            tested
                .map(|tested| reported(&tested)["_inDesiredState"].clone())
                .ok(),
            Some(json!(true))
        );
    }

    #[test]
    fn tests_a_missing_component_as_out_of_its_desired_state() {
        let fake = Fake::listing(&[Ok(listing(&[]))]);
        let tested = VSComponents::new(&fake).test(&wanting(&[VC], true));
        assert_eq!(
            tested
                .map(|tested| reported(&tested)["_inDesiredState"].clone())
                .ok(),
            Some(json!(false))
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
            set.map(|set| reported(&set).get("missing").cloned()).ok(),
            Some(Some(json!([])))
        );
    }

    #[test]
    fn fails_a_set_the_installer_leaves_unsettled() {
        let fake = Fake::listing(&[Ok(listing(&[])), Ok(listing(&[]))]);
        assert!(matches!(
            VSComponents::new(&fake).set(&wanting(&[VC], true)),
            Err(Error::Unsettled(value)) if value == Unsettled::Missing(vec![VC.to_owned()])
        ));
    }

    #[test]
    fn fails_a_set_when_the_installer_fails() {
        let fake = Fake::running(&[Ok(listing(&[]))], Ok(exited(1)));
        assert!(matches!(
            VSComponents::new(&fake).set(&wanting(&[VC], true)),
            Err(Error::InstallerFailed { code, printed }) if code == 1 && printed.is_empty()
        ));
    }

    #[test]
    fn fails_a_set_when_the_installer_cannot_run() {
        let fake = Fake::running(&[Ok(listing(&[]))], Err("not found".to_owned()));
        assert!(matches!(
            VSComponents::new(&fake).set(&wanting(&[VC], true)),
            Err(Error::ToolUnrunnable { tool: "setup", .. })
        ));
    }

    #[test]
    fn reports_a_restart_the_installer_needs() {
        let fake = Fake::running(&[Ok(listing(&[])), Ok(listing(&[VC]))], Ok(exited(3010)));
        VSComponents::new(&fake)
            .set(&wanting(&[VC], true))
            .expect("set");
        assert_eq!(fake.events.borrow().last(), Some(&Event::RebootRequired));
    }

    #[test]
    fn reports_no_restart_when_the_installer_is_done() {
        let fake = Fake::listing(&[Ok(listing(&[])), Ok(listing(&[VC]))]);
        VSComponents::new(&fake)
            .set(&wanting(&[VC], true))
            .expect("set");
        assert!(!fake.events.borrow().contains(&Event::RebootRequired));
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
