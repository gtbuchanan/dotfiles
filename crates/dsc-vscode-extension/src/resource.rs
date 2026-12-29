//! The `Dotfiles/VSCodeExtension` resource's shell: it asks `code` which
//! extensions are installed, and runs the one `code` command that settles
//! the rest, all through `Effects`.

use crate::effects::Effects;
use crate::error::Error;
use crate::event::Event;
use crate::instance::Instance;
use crate::{Unsettled, plan, settle_args};
use dotfiles_dsc_resource::{Resource, Tested};

/// The resource: a list of VS Code extensions kept installed or absent, as
/// `Instance` describes, reaching `code` through `effects`.
pub struct VSCodeExtension<E> {
    effects: E,
}

impl<E: Effects> VSCodeExtension<E> {
    /// The resource, acting through `effects`.
    pub fn new(effects: E) -> Self {
        Self { effects }
    }

    /// How far VS Code is from `instance` now.
    ///
    /// # Errors
    ///
    /// When `code` fails, or `instance` asks for extensions and VS Code
    /// isn't on PATH.
    fn observe(&self, instance: &Instance) -> Result<Unsettled, Error> {
        let listing = self.effects.list()?;
        plan::observe(instance, listing.as_deref())
    }
}

impl<E: Effects> Resource for VSCodeExtension<E> {
    type Instance = Instance;
    type Error = Error;

    const TYPE: &'static str = "Dotfiles/VSCodeExtension";
    const DESCRIPTION: &'static str = "A list of VS Code extensions, installed through one code --install-extension run when any is missing, or, where _exist is false, removed through one code --uninstall-extension run when any is installed.";
    const HANDLES_EXIST: bool = true;
    const IMPLEMENTS_PRETEST: bool = true;

    fn get(&self, instance: &Instance) -> Result<Instance, Error> {
        Ok(instance.report(&self.observe(instance)?))
    }

    fn test(&self, instance: &Instance) -> Result<Tested<Instance>, Error> {
        let unsettled = self.observe(instance)?;
        Ok(Tested {
            state: instance.report(&unsettled),
            in_desired_state: unsettled.is_settled(),
        })
    }

    fn set(&self, instance: &Instance) -> Result<Instance, Error> {
        let before = self.observe(instance)?;
        if before.is_settled() {
            return Ok(instance.report(&before));
        }
        self.effects.report(match &before {
            Unsettled::Missing(extensions) => Event::Installing {
                extensions: extensions.clone(),
            },
            Unsettled::Present(extensions) => Event::Uninstalling {
                extensions: extensions.clone(),
            },
        });
        self.effects.code(&settle_args(&before))?;
        let after = self.observe(instance)?;
        let reported = instance.report(&after);
        plan::verify(after)?;
        Ok(reported)
    }
}

#[cfg(test)]
mod tests {
    use super::VSCodeExtension;
    use crate::Unsettled;
    use crate::effects::Effects;
    use crate::error::Error;
    use crate::event::Event;
    use crate::fixtures::{instance, reported};
    use dotfiles_dsc_resource::Resource;
    use serde_json::json;
    use std::cell::RefCell;
    use std::collections::VecDeque;

    /// `code` as queued listings, one per `list`, and recorded runs.
    #[derive(Default)]
    struct Fake {
        /// What each `list` answers in turn: `None` where VS Code isn't on
        /// PATH.
        listings: RefCell<VecDeque<Option<&'static str>>>,
        /// Whether `code` fails.
        failing: bool,
        runs: RefCell<Vec<Vec<String>>>,
        events: RefCell<Vec<Event>>,
    }

    impl Fake {
        fn listing(listings: &[Option<&'static str>]) -> Self {
            Self {
                listings: RefCell::new(listings.iter().copied().collect()),
                ..Self::default()
            }
        }

        fn runs(&self) -> Vec<Vec<String>> {
            self.runs.borrow().clone()
        }
    }

    impl Effects for &Fake {
        fn report(&self, event: Event) {
            self.events.borrow_mut().push(event);
        }

        fn list(&self) -> Result<Option<String>, Error> {
            Ok(self
                .listings
                .borrow_mut()
                .pop_front()
                .expect("a listing queued")
                .map(str::to_owned))
        }

        fn code(&self, args: &[String]) -> Result<(), Error> {
            self.runs.borrow_mut().push(args.to_vec());
            if self.failing {
                Err(Error::CodeFailed {
                    args: args.to_vec(),
                    printed: "code failed".to_owned(),
                })
            } else {
                Ok(())
            }
        }
    }

    fn wanted() -> crate::instance::Instance {
        instance(json!({"extensions": ["a.a", "b.b"]}))
    }

    #[test]
    fn gets_the_missing_extensions() {
        let fake = Fake::listing(&[Some("a.a\n")]);
        let result = VSCodeExtension::new(&fake).get(&wanted()).expect("get");
        assert_eq!(reported(&result)["missing"], json!(["b.b"]));
    }

    #[test]
    fn tests_a_list_with_one_missing_as_out_of_state() {
        let fake = Fake::listing(&[Some("a.a\n")]);
        let in_desired_state = VSCodeExtension::new(&fake)
            .test(&wanted())
            .expect("test")
            .in_desired_state;
        assert!(!in_desired_state);
    }

    #[test]
    fn tests_a_list_all_installed_as_in_state() {
        let fake = Fake::listing(&[Some("a.a\nb.b\n")]);
        let in_desired_state = VSCodeExtension::new(&fake)
            .test(&wanted())
            .expect("test")
            .in_desired_state;
        assert!(in_desired_state);
    }

    #[test]
    fn tests_an_absent_list_without_vs_code_as_in_state() {
        let fake = Fake::listing(&[None]);
        let absent = instance(json!({"extensions": ["a.a"], "_exist": false}));
        let in_desired_state = VSCodeExtension::new(&fake)
            .test(&absent)
            .expect("test")
            .in_desired_state;
        assert!(in_desired_state);
    }

    #[test]
    fn sets_a_settled_list_without_running_code() {
        let fake = Fake::listing(&[Some("a.a\nb.b\n")]);
        VSCodeExtension::new(&fake).set(&wanted()).expect("set");
        assert_eq!(fake.runs(), Vec::<Vec<String>>::new());
    }

    #[test]
    fn sets_a_list_by_installing_only_the_missing() {
        let fake = Fake::listing(&[Some("a.a\n"), Some("a.a\nb.b\n")]);
        VSCodeExtension::new(&fake).set(&wanted()).expect("set");
        assert_eq!(fake.runs(), [["--install-extension", "b.b"]]);
    }

    #[test]
    fn sets_an_absent_list_by_uninstalling_the_installed() {
        let fake = Fake::listing(&[Some("a.a\n"), Some("")]);
        let absent = instance(json!({"extensions": ["a.a", "b.b"], "_exist": false}));
        VSCodeExtension::new(&fake).set(&absent).expect("set");
        assert_eq!(fake.runs(), [["--uninstall-extension", "a.a"]]);
    }

    #[test]
    fn reports_the_list_as_code_leaves_it() {
        let fake = Fake::listing(&[Some(""), Some("a.a\nb.b\n")]);
        let result = VSCodeExtension::new(&fake).set(&wanted()).expect("set");
        assert_eq!(
            reported(&result),
            json!({"extensions": ["a.a", "b.b"], "missing": []})
        );
    }

    #[test]
    fn fails_to_set_when_code_fails() {
        let fake = Fake {
            failing: true,
            ..Fake::listing(&[Some("")])
        };
        assert!(matches!(
            VSCodeExtension::new(&fake).set(&wanted()),
            Err(Error::CodeFailed { printed, .. }) if printed == "code failed"
        ));
    }

    #[test]
    fn fails_to_set_when_code_leaves_an_extension_missing() {
        let fake = Fake::listing(&[Some(""), Some("a.a\n")]);
        assert!(matches!(
            VSCodeExtension::new(&fake).set(&wanted()),
            Err(Error::Unsettled(left)) if left == Unsettled::Missing(vec!["b.b".to_owned()])
        ));
    }

    #[test]
    fn reports_installing_the_missing_extensions() {
        let fake = Fake::listing(&[Some("a.a\n"), Some("a.a\nb.b\n")]);
        VSCodeExtension::new(&fake).set(&wanted()).expect("set");
        assert_eq!(
            *fake.events.borrow(),
            [Event::Installing {
                extensions: vec!["b.b".to_owned()]
            }]
        );
    }

    #[test]
    fn reports_uninstalling_the_present_extensions() {
        let fake = Fake::listing(&[Some("a.a\n"), Some("")]);
        let absent = instance(json!({"extensions": ["a.a"], "_exist": false}));
        VSCodeExtension::new(&fake).set(&absent).expect("set");
        assert_eq!(
            *fake.events.borrow(),
            [Event::Uninstalling {
                extensions: vec!["a.a".to_owned()]
            }]
        );
    }

    #[test]
    fn reports_nothing_when_the_list_is_settled() {
        let fake = Fake::listing(&[Some("a.a\nb.b\n")]);
        VSCodeExtension::new(&fake).set(&wanted()).expect("set");
        assert_eq!(*fake.events.borrow(), []);
    }
}
