//! The `Dotfiles.Windows/Shortcut` resource's shell: it reads the link at an
//! instance's path, and writes or removes it as `plan` decides, all through
//! `Effects`.

use crate::effects::Effects;
use crate::error::Error;
use crate::in_desired_state;
use crate::instance::Instance;
use crate::plan::{self, Step};
use dotfiles_dsc_resource::{Resource, Tested};

/// The resource: one shell link, as `Instance` describes, reaching the link
/// through `effects`.
pub struct Shortcut<E> {
    effects: E,
}

impl<E: Effects> Shortcut<E> {
    /// The resource, acting through `effects`.
    pub fn new(effects: E) -> Self {
        Self { effects }
    }
}

impl<E: Effects> Resource for Shortcut<E> {
    type Instance = Instance;
    type Error = Error;

    const TYPE: &'static str = "Dotfiles.Windows/Shortcut";
    const DESCRIPTION: &'static str =
        "One shell link (.lnk) file, pointing at a target, such as a Start menu entry.";
    const HANDLES_EXIST: bool = true;
    const IMPLEMENTS_PRETEST: bool = true;

    fn get(&self, instance: &Instance) -> Result<Instance, Error> {
        Ok(instance.report(self.effects.target(&instance.path)?))
    }

    fn test(&self, instance: &Instance) -> Result<Tested<Instance>, Error> {
        let actual = self.effects.target(&instance.path)?;
        let settled = in_desired_state(instance.exist.0, actual.as_deref(), &instance.target);
        Ok(Tested {
            state: instance.report(actual),
            in_desired_state: settled,
        })
    }

    fn set(&self, instance: &Instance) -> Result<Instance, Error> {
        let actual = self.effects.target(&instance.path)?;
        match plan::step(instance, actual.as_deref()) {
            Step::Keep => {}
            Step::Write => self.effects.write(&instance.path, &instance.target)?,
            Step::Remove => self.effects.remove(&instance.path)?,
        }
        Ok(instance.report(self.effects.target(&instance.path)?))
    }
}

#[cfg(test)]
mod tests {
    use super::Shortcut;
    use crate::effects::Effects;
    use crate::error::{Access, Error};
    use crate::fixtures::{TARGET, instance, reported};
    use dotfiles_dsc_resource::Resource;
    use serde_json::json;
    use std::cell::{Cell, RefCell};
    use std::io;
    use std::path::Path;

    /// One link held in memory, which `write` and `remove` change.
    #[derive(Default)]
    struct Fake {
        link: RefCell<Option<String>>,
        /// Whether reading the link fails.
        unreadable: bool,
        /// Whether `write` and `remove` fail.
        failing: bool,
        writes: Cell<usize>,
        removes: Cell<usize>,
    }

    impl Fake {
        fn linking(target: &str) -> Self {
            Self {
                link: RefCell::new(Some(target.to_owned())),
                ..Self::default()
            }
        }
    }

    impl Effects for &Fake {
        fn target(&self, path: &Path) -> Result<Option<String>, Error> {
            if self.unreadable {
                return Err(Error::OffWindows {
                    path: path.to_owned(),
                    access: Access::Read,
                });
            }
            Ok(self.link.borrow().clone())
        }

        fn write(&self, path: &Path, target: &str) -> Result<(), Error> {
            self.writes.set(self.writes.get() + 1);
            if self.failing {
                return Err(Error::ParentUncreatable {
                    path: path.to_owned(),
                    source: io::ErrorKind::PermissionDenied.into(),
                });
            }
            *self.link.borrow_mut() = Some(target.to_owned());
            Ok(())
        }

        fn remove(&self, path: &Path) -> Result<(), Error> {
            self.removes.set(self.removes.get() + 1);
            if self.failing {
                return Err(Error::Undeletable {
                    path: path.to_owned(),
                    source: io::ErrorKind::PermissionDenied.into(),
                });
            }
            *self.link.borrow_mut() = None;
            Ok(())
        }
    }

    #[test]
    fn gets_the_link_with_its_own_target() {
        let fake = Fake::linking(r"C:\Old.exe");
        let result = Shortcut::new(&fake).get(&instance(true)).expect("get");
        assert_eq!(reported(&result)["target"], json!(r"C:\Old.exe"));
    }

    #[test]
    fn fails_on_a_link_it_cannot_read() {
        let fake = Fake {
            unreadable: true,
            ..Fake::default()
        };
        assert!(matches!(
            Shortcut::new(&fake).get(&instance(true)),
            Err(Error::OffWindows { .. })
        ));
    }

    #[test]
    fn tests_a_link_to_another_target_as_out_of_state() {
        let fake = Fake::linking(r"C:\Old.exe");
        let in_desired_state = Shortcut::new(&fake)
            .test(&instance(true))
            .expect("test")
            .in_desired_state;
        assert!(!in_desired_state);
    }

    #[test]
    fn tests_a_link_to_the_target_as_in_state() {
        let fake = Fake::linking(TARGET);
        let in_desired_state = Shortcut::new(&fake)
            .test(&instance(true))
            .expect("test")
            .in_desired_state;
        assert!(in_desired_state);
    }

    #[test]
    fn sets_a_link_to_the_target_without_writing() {
        let fake = Fake::linking(TARGET);
        Shortcut::new(&fake).set(&instance(true)).expect("set");
        assert_eq!(fake.writes.get(), 0);
    }

    #[test]
    fn sets_a_missing_link_by_writing_it() {
        let fake = Fake::default();
        let result = Shortcut::new(&fake).set(&instance(true)).expect("set");
        assert_eq!(
            reported(&result),
            json!({"path": r"C:\Links\WezTerm.lnk", "target": TARGET, "_exist": true})
        );
    }

    #[test]
    fn sets_an_unwanted_link_by_removing_it() {
        let fake = Fake::linking(TARGET);
        let result = Shortcut::new(&fake).set(&instance(false)).expect("set");
        assert_eq!(reported(&result)["_exist"], json!(false));
    }

    #[test]
    fn sets_a_missing_unwanted_link_without_removing() {
        let fake = Fake::default();
        Shortcut::new(&fake).set(&instance(false)).expect("set");
        assert_eq!(fake.removes.get(), 0);
    }

    #[test]
    fn fails_to_set_when_the_link_cannot_be_written() {
        let fake = Fake {
            failing: true,
            ..Fake::default()
        };
        assert!(matches!(
            Shortcut::new(&fake).set(&instance(true)),
            Err(Error::ParentUncreatable { .. })
        ));
    }

    #[test]
    fn fails_to_set_when_the_link_cannot_be_removed() {
        let fake = Fake {
            failing: true,
            ..Fake::linking(TARGET)
        };
        assert!(matches!(
            Shortcut::new(&fake).set(&instance(false)),
            Err(Error::Undeletable { .. })
        ));
    }
}
