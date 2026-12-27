//! The `Dotfiles/MiseInstall` resource's shell: it asks mise which pins are
//! missing, and runs `mise install` when any are, all through `Effects`.

use crate::effects::Effects;
use crate::event::Event;
use crate::instance::Instance;
use crate::{missing_tools, plan};
use dotfiles_dsc_resource::Resource;

/// The resource: every tool the global mise config pins, installed,
/// reaching mise through `effects`.
pub struct MiseInstall<E> {
    effects: E,
}

impl<E: Effects> MiseInstall<E> {
    /// The resource, acting through `effects`.
    pub fn new(effects: E) -> Self {
        Self { effects }
    }

    /// Each pinned tool not installed, as mise's listing names them. The one
    /// listing decides both whether anything is missing and what, so the two
    /// can't disagree; a pin `mise install` skips stays named, and fails
    /// `set`.
    ///
    /// # Errors
    ///
    /// When mise fails, or prints something other than its listing.
    fn missing(&self) -> Result<Vec<String>, String> {
        missing_tools(&self.effects.list()?)
    }
}

impl<E: Effects> Resource for MiseInstall<E> {
    type Instance = Instance;
    type Error = String;

    fn get(&self, _instance: &Instance) -> Result<Instance, String> {
        Ok(Instance::report(self.missing()?, false))
    }

    fn test(&self, _instance: &Instance) -> Result<Instance, String> {
        Ok(Instance::report(self.missing()?, true))
    }

    fn set(&self, _instance: &Instance) -> Result<Instance, String> {
        let missing = self.missing()?;
        if missing.is_empty() {
            return Ok(Instance::report(Vec::new(), false));
        }
        self.effects.report(Event::Installing { tools: missing });
        self.effects.install()?;
        let left = self.missing()?;
        plan::verify(&left)?;
        Ok(Instance::report(left, false))
    }
}

#[cfg(test)]
mod tests {
    use super::MiseInstall;
    use crate::effects::Effects;
    use crate::event::Event;
    use crate::instance::Instance;
    use dotfiles_dsc_resource::Resource;
    use std::cell::{Cell, RefCell};
    use std::collections::VecDeque;

    /// mise as queued listings, one per `list`, and counted installs.
    #[derive(Default)]
    struct Fake {
        /// What each `list` answers in turn, as `mise ls --missing --json`.
        listings: RefCell<VecDeque<Result<&'static str, &'static str>>>,
        /// Whether `install` fails.
        failing: bool,
        installs: Cell<usize>,
        events: RefCell<Vec<Event>>,
    }

    impl Fake {
        fn listing(listings: &[Result<&'static str, &'static str>]) -> Self {
            Self {
                listings: RefCell::new(listings.iter().copied().collect()),
                ..Self::default()
            }
        }
    }

    impl Effects for &Fake {
        fn list(&self) -> Result<String, String> {
            self.listings
                .borrow_mut()
                .pop_front()
                .expect("a listing queued")
                .map(str::to_owned)
                .map_err(str::to_owned)
        }

        fn install(&self) -> Result<(), String> {
            self.installs.set(self.installs.get() + 1);
            if self.failing {
                Err("mise install failed".to_owned())
            } else {
                Ok(())
            }
        }

        fn report(&self, event: Event) {
            self.events.borrow_mut().push(event);
        }
    }

    const NONE: &str = "{}";
    const JQ: &str = r#"{"jq": [{"version": "1.8.2", "installed": false}]}"#;

    fn any() -> Instance {
        serde_json::from_str("{}").expect("an instance")
    }

    fn reported(instance: &Instance) -> serde_json::Value {
        serde_json::to_value(instance).expect("JSON")
    }

    #[test]
    fn gets_the_missing_pins() {
        let fake = Fake::listing(&[Ok(JQ)]);
        let result = MiseInstall::new(&fake).get(&any()).expect("get");
        assert_eq!(
            reported(&result)["missing"],
            serde_json::json!(["jq@1.8.2"])
        );
    }

    #[test]
    fn tests_a_missing_pin_out_of_state() {
        let fake = Fake::listing(&[Ok(JQ)]);
        let result = MiseInstall::new(&fake).test(&any()).expect("test");
        assert_eq!(
            reported(&result)["_inDesiredState"],
            serde_json::json!(false)
        );
    }

    #[test]
    fn fails_when_the_listing_fails() {
        let fake = Fake::listing(&[Err("mise ls failed")]);
        assert_eq!(
            MiseInstall::new(&fake).test(&any()).map(|_| ()),
            Err("mise ls failed".to_owned())
        );
    }

    #[test]
    fn sets_without_installing_when_nothing_is_missing() {
        let fake = Fake::listing(&[Ok(NONE)]);
        MiseInstall::new(&fake).set(&any()).expect("set");
        assert_eq!(fake.installs.get(), 0);
    }

    #[test]
    fn sets_a_missing_pin_by_installing() {
        let fake = Fake::listing(&[Ok(JQ), Ok(NONE)]);
        MiseInstall::new(&fake).set(&any()).expect("set");
        assert_eq!(fake.installs.get(), 1);
    }

    #[test]
    fn reports_installing_the_missing_pins() {
        let fake = Fake::listing(&[Ok(JQ), Ok(NONE)]);
        MiseInstall::new(&fake).set(&any()).expect("set");
        assert_eq!(
            *fake.events.borrow(),
            [Event::Installing {
                tools: vec!["jq@1.8.2".to_owned()]
            }]
        );
    }

    #[test]
    fn reports_nothing_when_nothing_is_missing() {
        let fake = Fake::listing(&[Ok(NONE)]);
        MiseInstall::new(&fake).set(&any()).expect("set");
        assert!(fake.events.borrow().is_empty());
    }

    #[test]
    fn reports_nothing_missing_after_an_install() {
        let fake = Fake::listing(&[Ok(JQ), Ok(NONE)]);
        let result = MiseInstall::new(&fake).set(&any()).expect("set");
        assert_eq!(reported(&result), serde_json::json!({"missing": []}));
    }

    #[test]
    fn fails_to_set_when_the_install_fails() {
        let fake = Fake {
            failing: true,
            ..Fake::listing(&[Ok(JQ)])
        };
        assert_eq!(
            MiseInstall::new(&fake).set(&any()).map(|_| ()),
            Err("mise install failed".to_owned())
        );
    }

    #[test]
    fn fails_to_set_when_the_install_leaves_a_pin_missing() {
        let fake = Fake::listing(&[Ok(JQ), Ok(JQ)]);
        assert_eq!(
            MiseInstall::new(&fake).set(&any()).map(|_| ()),
            Err("mise install left jq@1.8.2 missing".to_owned())
        );
    }
}
