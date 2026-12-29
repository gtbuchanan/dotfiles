//! The `Dotfiles.Windows/AppExecutionAlias` resource's shell: it reads
//! what's at an alias's path, and removes the alias where `step` says to,
//! all through `Effects`.

use crate::effects::Effects;
use crate::error::Error;
use crate::instance::Instance;
use crate::{Found, Step, alias_path, in_desired_state, step};
use dotfiles_dsc_resource::{Resource, Tested};
use std::path::PathBuf;

/// The resource: one app execution alias, as `Instance` describes, reaching
/// it through `effects`.
pub struct AppExecutionAlias<E> {
    effects: E,
}

impl<E: Effects> AppExecutionAlias<E> {
    /// The resource, acting through `effects`.
    pub fn new(effects: E) -> Self {
        Self { effects }
    }

    /// Where `instance`'s alias sits.
    ///
    /// # Errors
    ///
    /// When `LOCALAPPDATA` isn't set, or the name isn't one file name.
    fn path(&self, instance: &Instance) -> Result<PathBuf, Error> {
        let local_app_data = self.effects.local_app_data().ok_or(Error::NoLocalAppData)?;
        alias_path(&local_app_data, &instance.name)
    }
}

impl<E: Effects> Resource for AppExecutionAlias<E> {
    type Instance = Instance;
    type Error = Error;

    const TYPE: &'static str = "Dotfiles.Windows/AppExecutionAlias";
    const DESCRIPTION: &'static str = "One app execution alias, the reparse point an app installs under WindowsApps, kept removed. Creating one is the app's own job.";
    const HANDLES_EXIST: bool = true;
    const IMPLEMENTS_PRETEST: bool = true;

    fn get(&self, instance: &Instance) -> Result<Instance, Error> {
        let found = self.effects.find(&self.path(instance)?)?;
        Ok(instance.report(found))
    }

    fn test(&self, instance: &Instance) -> Result<Tested<Instance>, Error> {
        let found = self.effects.find(&self.path(instance)?)?;
        Ok(Tested {
            state: instance.report(found),
            in_desired_state: in_desired_state(instance.exist.0, found),
        })
    }

    fn set(&self, instance: &Instance) -> Result<Instance, Error> {
        let path = self.path(instance)?;
        let found = self.effects.find(&path)?;
        let after = match step(instance.exist.0, found)? {
            Step::Leave => found,
            Step::Remove => {
                self.effects.remove(&path)?;
                Found::Missing
            }
        };
        Ok(instance.report(after))
    }
}

#[cfg(test)]
mod tests {
    use super::AppExecutionAlias;
    use crate::Found;
    use crate::effects::Effects;
    use crate::error::Error;
    use crate::fixtures::{instance, reported};
    use dotfiles_dsc_resource::Resource;
    use serde_json::json;
    use std::cell::RefCell;
    use std::io;
    use std::path::{Path, PathBuf};

    /// One path's contents held in memory, which `remove` empties.
    struct Fake {
        local_app_data: Option<PathBuf>,
        found: RefCell<Found>,
        /// Whether `remove` fails.
        failing: bool,
        removed: RefCell<Vec<PathBuf>>,
    }

    impl Fake {
        fn finding(found: Found) -> Self {
            Self {
                local_app_data: Some(PathBuf::from("local")),
                found: RefCell::new(found),
                failing: false,
                removed: RefCell::new(Vec::new()),
            }
        }
    }

    impl Effects for &Fake {
        fn local_app_data(&self) -> Option<PathBuf> {
            self.local_app_data.clone()
        }

        fn find(&self, _: &Path) -> Result<Found, Error> {
            Ok(*self.found.borrow())
        }

        fn remove(&self, path: &Path) -> Result<(), Error> {
            self.removed.borrow_mut().push(path.to_path_buf());
            if self.failing {
                return Err(Error::Undeletable {
                    path: path.to_path_buf(),
                    source: io::ErrorKind::PermissionDenied.into(),
                });
            }
            *self.found.borrow_mut() = Found::Missing;
            Ok(())
        }
    }

    #[test]
    fn gets_an_alias_as_existing() {
        let fake = Fake::finding(Found::Alias);
        let result = AppExecutionAlias::new(&fake)
            .get(&instance(false))
            .expect("get");
        assert_eq!(reported(&result), json!({"name": "wt.exe"}));
    }

    #[test]
    fn fails_without_local_app_data() {
        let fake = Fake {
            local_app_data: None,
            ..Fake::finding(Found::Alias)
        };
        assert!(matches!(
            AppExecutionAlias::new(&fake).get(&instance(false)),
            Err(Error::NoLocalAppData)
        ));
    }

    #[test]
    fn tests_an_unwanted_alias_as_out_of_state() {
        let fake = Fake::finding(Found::Alias);
        let in_desired_state = AppExecutionAlias::new(&fake)
            .test(&instance(false))
            .expect("test")
            .in_desired_state;
        assert!(!in_desired_state);
    }

    #[test]
    fn tests_something_else_at_the_path_as_in_state() {
        let fake = Fake::finding(Found::Other);
        let in_desired_state = AppExecutionAlias::new(&fake)
            .test(&instance(false))
            .expect("test")
            .in_desired_state;
        assert!(in_desired_state);
    }

    #[test]
    fn sets_an_unwanted_alias_by_removing_it_under_windows_apps() {
        let fake = Fake::finding(Found::Alias);
        AppExecutionAlias::new(&fake)
            .set(&instance(false))
            .expect("set");
        assert_eq!(
            *fake.removed.borrow(),
            [Path::new("local")
                .join("Microsoft")
                .join("WindowsApps")
                .join("wt.exe")]
        );
    }

    #[test]
    fn reports_a_removed_alias_as_gone() {
        let fake = Fake::finding(Found::Alias);
        let result = AppExecutionAlias::new(&fake)
            .set(&instance(false))
            .expect("set");
        assert_eq!(
            reported(&result),
            json!({"name": "wt.exe", "_exist": false})
        );
    }

    #[test]
    fn sets_something_else_at_the_path_without_removing_it() {
        let fake = Fake::finding(Found::Other);
        AppExecutionAlias::new(&fake)
            .set(&instance(false))
            .expect("set");
        assert_eq!(*fake.removed.borrow(), Vec::<PathBuf>::new());
    }

    #[test]
    fn refuses_to_set_a_missing_alias_wanted() {
        let fake = Fake::finding(Found::Missing);
        assert!(matches!(
            AppExecutionAlias::new(&fake).set(&instance(true)),
            Err(Error::AliasUncreatable)
        ));
    }

    #[test]
    fn fails_to_set_when_the_alias_cannot_be_removed() {
        let fake = Fake {
            failing: true,
            ..Fake::finding(Found::Alias)
        };
        assert!(matches!(
            AppExecutionAlias::new(&fake).set(&instance(false)),
            Err(Error::Undeletable { path, .. })
                if path == Path::new("local").join("Microsoft").join("WindowsApps").join("wt.exe")
        ));
    }
}
