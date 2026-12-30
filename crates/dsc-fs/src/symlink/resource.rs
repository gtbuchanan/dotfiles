//! The `Dotfiles/Symlink` resource's shell: it reads what sits at an
//! instance's path, and creates or removes the link as `plan` decides, all
//! through `Effects`.

use crate::symlink::Error;
use crate::symlink::effects::Effects;
use crate::symlink::in_desired_state;
use crate::symlink::instance::Instance;
use crate::symlink::plan::{self, Step};
use dotfiles_dsc_resource::{Resource, Tested};

/// The resource: one symbolic link, as `Instance` describes, reaching it
/// through `effects`.
pub struct Symlink<E> {
    effects: E,
}

impl<E: Effects> Symlink<E> {
    /// The resource, acting through `effects`.
    pub fn new(effects: E) -> Self {
        Self { effects }
    }
}

impl<E: Effects> Resource for Symlink<E> {
    type Instance = Instance;
    type Error = Error;

    const TYPE: &'static str = "Dotfiles/Symlink";
    const DESCRIPTION: &'static str = "One symbolic link, pointing at a target.";
    const HANDLES_EXIST: bool = true;
    const IMPLEMENTS_PRETEST: bool = true;

    fn get(&self, instance: &Instance) -> Result<Instance, Error> {
        Ok(instance.report(self.effects.find(&instance.path)?))
    }

    fn test(&self, instance: &Instance) -> Result<Tested<Instance>, Error> {
        let found = self.effects.find(&instance.path)?;
        let settled = in_desired_state(instance.exist.0, &found, &instance.target);
        Ok(Tested {
            state: instance.report(found),
            in_desired_state: settled,
        })
    }

    fn set(&self, instance: &Instance) -> Result<Instance, Error> {
        let found = self.effects.find(&instance.path)?;
        match plan::step(instance, &found) {
            Step::Keep => {}
            Step::Create => self.effects.create(&instance.path, &instance.target)?,
            Step::Remove => self.effects.remove(&instance.path)?,
        }
        self.get(instance)
    }
}

#[cfg(test)]
mod tests {
    use super::Symlink;
    use crate::symlink::Error;
    use crate::symlink::Found;
    use crate::symlink::effects::Effects;
    use crate::symlink::fixtures::{TARGET, instance, reported};
    use dotfiles_dsc_resource::Resource;
    use serde_json::json;
    use std::cell::{Cell, RefCell};
    use std::io;
    use std::path::{Path, PathBuf};

    /// What sits at one path, held in memory, which `create` and `remove`
    /// change.
    struct Fake {
        found: RefCell<Found>,
        /// Whether `find` fails.
        unreadable: bool,
        /// Whether `create` and `remove` fail.
        failing: bool,
        creates: Cell<usize>,
        removes: Cell<usize>,
    }

    impl Fake {
        fn finding(found: Found) -> Self {
            Self {
                found: RefCell::new(found),
                unreadable: false,
                failing: false,
                creates: Cell::new(0),
                removes: Cell::new(0),
            }
        }

        fn linking(target: &str) -> Self {
            Self::finding(Found::Symlink(PathBuf::from(target)))
        }
    }

    impl Effects for &Fake {
        fn find(&self, path: &Path) -> Result<Found, Error> {
            if self.unreadable {
                return Err(Error::Uninspectable {
                    path: path.to_owned(),
                    source: io::ErrorKind::PermissionDenied.into(),
                });
            }
            Ok(match &*self.found.borrow() {
                Found::Missing => Found::Missing,
                Found::Symlink(target) => Found::Symlink(target.clone()),
                Found::Other => Found::Other,
            })
        }

        fn create(&self, path: &Path, target: &Path) -> Result<(), Error> {
            self.creates.set(self.creates.get() + 1);
            if self.failing {
                return Err(Error::StagedLinkUnwritable {
                    path: path.to_owned(),
                    source: io::ErrorKind::PermissionDenied.into(),
                });
            }
            *self.found.borrow_mut() = Found::Symlink(target.to_path_buf());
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
            *self.found.borrow_mut() = Found::Missing;
            Ok(())
        }
    }

    #[test]
    fn gets_the_link_with_its_own_target() {
        let fake = Fake::linking("/old");
        let result = Symlink::new(&fake).get(&instance(true)).expect("get");
        assert_eq!(reported(&result)["target"], json!("/old"));
    }

    #[test]
    fn fails_on_a_path_it_cannot_inspect() {
        let fake = Fake {
            unreadable: true,
            ..Fake::finding(Found::Missing)
        };
        assert!(matches!(
            Symlink::new(&fake).get(&instance(true)),
            Err(Error::Uninspectable { .. })
        ));
    }

    #[test]
    fn tests_a_link_to_another_target_as_out_of_state() {
        let fake = Fake::linking("/old");
        let in_desired_state = Symlink::new(&fake)
            .test(&instance(true))
            .expect("test")
            .in_desired_state;
        assert!(!in_desired_state);
    }

    #[test]
    fn tests_a_link_to_the_target_as_in_state() {
        let fake = Fake::linking(TARGET);
        let in_desired_state = Symlink::new(&fake)
            .test(&instance(true))
            .expect("test")
            .in_desired_state;
        assert!(in_desired_state);
    }

    #[test]
    fn sets_a_link_to_the_target_without_creating() {
        let fake = Fake::linking(TARGET);
        Symlink::new(&fake).set(&instance(true)).expect("set");
        assert_eq!(fake.creates.get(), 0);
    }

    #[test]
    fn sets_a_missing_link_by_creating_it() {
        let fake = Fake::finding(Found::Missing);
        let result = Symlink::new(&fake).set(&instance(true)).expect("set");
        assert_eq!(
            reported(&result),
            json!({"path": "/home/user/agent.sh", "target": TARGET, "_exist": true})
        );
    }

    #[test]
    fn sets_an_unwanted_link_by_removing_it() {
        let fake = Fake::linking(TARGET);
        let result = Symlink::new(&fake).set(&instance(false)).expect("set");
        assert_eq!(reported(&result)["_exist"], json!(false));
    }

    #[test]
    fn sets_a_file_that_is_no_link_without_removing_it() {
        let fake = Fake::finding(Found::Other);
        Symlink::new(&fake).set(&instance(false)).expect("set");
        assert_eq!(fake.removes.get(), 0);
    }

    #[test]
    fn fails_to_set_when_the_link_cannot_be_created() {
        let fake = Fake {
            failing: true,
            ..Fake::finding(Found::Missing)
        };
        assert!(matches!(
            Symlink::new(&fake).set(&instance(true)),
            Err(Error::StagedLinkUnwritable { .. })
        ));
    }

    #[test]
    fn fails_to_set_when_the_link_cannot_be_removed() {
        let fake = Fake {
            failing: true,
            ..Fake::linking(TARGET)
        };
        assert!(matches!(
            Symlink::new(&fake).set(&instance(false)),
            Err(Error::Undeletable { .. })
        ));
    }
}
