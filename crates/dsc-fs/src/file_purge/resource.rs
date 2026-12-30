//! The `Dotfiles/FilePurge` resource's shell: it lists the matching files,
//! deletes each, and reports the ones it may not delete, all through
//! `Effects`.

use crate::file_purge::Warning;
use crate::file_purge::effects::Effects;
use crate::file_purge::error::Error;
use crate::file_purge::instance::Instance;
use crate::file_purge::plan::{self, Removal};
use dotfiles_dsc_resource::{Resource, Tested};

/// The resource: one directory and extension, as `Instance` describes,
/// reaching the directory through `effects`.
pub struct FilePurge<E> {
    effects: E,
}

impl<E: Effects> FilePurge<E> {
    /// The resource, acting through `effects`.
    pub fn new(effects: E) -> Self {
        Self { effects }
    }

    /// The files in `instance`'s directory that match its extension now.
    ///
    /// # Errors
    ///
    /// When the directory exists but can't be read.
    fn matching(&self, instance: &Instance) -> Result<Vec<String>, Error> {
        self.effects
            .matching(&instance.directory, &instance.extension)
    }
}

impl<E: Effects> Resource for FilePurge<E> {
    type Instance = Instance;
    type Error = Error;

    const TYPE: &'static str = "Dotfiles/FilePurge";
    const DESCRIPTION: &'static str = "One directory kept free of files with one extension, such as the .lnk shortcuts installers leave on the desktop.";
    const HANDLES_EXIST: bool = false;
    const IMPLEMENTS_PRETEST: bool = false;

    fn get(&self, instance: &Instance) -> Result<Instance, Error> {
        Ok(instance.report(self.matching(instance)?))
    }

    fn test(&self, instance: &Instance) -> Result<Tested<Instance>, Error> {
        let files = self.matching(instance)?;
        let settled = files.is_empty();
        Ok(Tested {
            state: instance.report(files),
            in_desired_state: settled,
        })
    }

    fn set(&self, instance: &Instance) -> Result<Instance, Error> {
        for name in self.matching(instance)? {
            let path = instance.directory.join(name);
            match plan::removal(&path, self.effects.remove(&path)) {
                Removal::Removed => {}
                Removal::Refused(path) => self.effects.warn(&Warning::Refused { path }),
                Removal::Failed(source) => return Err(Error::Undeletable { path, source }),
            }
        }
        Ok(instance.report(self.matching(instance)?))
    }
}

#[cfg(test)]
mod tests {
    use super::FilePurge;
    use crate::file_purge::Warning;
    use crate::file_purge::effects::Effects;
    use crate::file_purge::error::Error;
    use crate::file_purge::instance::Instance;
    use dotfiles_dsc_resource::Resource;
    use std::cell::RefCell;
    use std::collections::BTreeSet;
    use std::io::{self, ErrorKind};
    use std::path::{Path, PathBuf};

    /// A directory's matching files held in memory, which `remove` deletes
    /// unless it's told to refuse one.
    #[derive(Default)]
    struct Fake {
        files: RefCell<BTreeSet<String>>,
        /// A file `remove` fails on, and how.
        refusing: Option<(&'static str, ErrorKind)>,
        warnings: RefCell<Vec<Warning>>,
    }

    impl Fake {
        fn holding(files: &[&str]) -> Self {
            Self {
                files: RefCell::new(files.iter().map(|&name| name.to_owned()).collect()),
                ..Self::default()
            }
        }

        fn files(&self) -> Vec<String> {
            self.files.borrow().iter().cloned().collect()
        }
    }

    impl Effects for &Fake {
        fn matching(&self, _: &Path, _: &str) -> Result<Vec<String>, Error> {
            Ok(self.files())
        }

        fn remove(&self, path: &Path) -> io::Result<()> {
            let name = path.file_name().expect("a name").to_string_lossy();
            if let Some((refused, kind)) = self.refusing
                && name == refused
            {
                return Err(io::Error::from(kind));
            }
            self.files.borrow_mut().remove(name.as_ref());
            Ok(())
        }

        fn warn(&self, warning: &Warning) {
            self.warnings.borrow_mut().push(warning.clone());
        }
    }

    fn desktop() -> Instance {
        serde_json::from_value(serde_json::json!({"directory": "desktop", "extension": "lnk"}))
            .expect("an instance")
    }

    #[test]
    fn purge_deletes_the_matching_files() {
        let fake = Fake::holding(&["a.lnk", "b.LNK"]);
        FilePurge::new(&fake).set(&desktop()).expect("set");
        assert_eq!(fake.files(), Vec::<String>::new());
    }

    #[test]
    fn purge_reports_a_file_it_may_not_delete() {
        let fake = Fake {
            refusing: Some(("a.lnk", ErrorKind::PermissionDenied)),
            ..Fake::holding(&["a.lnk"])
        };
        FilePurge::new(&fake).set(&desktop()).expect("set");
        assert_eq!(
            *fake.warnings.borrow(),
            [Warning::Refused {
                path: PathBuf::from("desktop").join("a.lnk")
            }]
        );
    }

    #[test]
    fn purge_deletes_the_files_after_one_it_may_not_delete() {
        let fake = Fake {
            refusing: Some(("a.lnk", ErrorKind::PermissionDenied)),
            ..Fake::holding(&["a.lnk", "b.lnk"])
        };
        FilePurge::new(&fake).set(&desktop()).expect("set");
        assert_eq!(fake.files(), ["a.lnk"]);
    }

    #[test]
    fn purge_fails_on_an_error_other_than_permission() {
        let fake = Fake {
            refusing: Some(("a.lnk", ErrorKind::Other)),
            ..Fake::holding(&["a.lnk"])
        };
        assert!(matches!(
            FilePurge::new(&fake).set(&desktop()),
            Err(Error::Undeletable { path, .. }) if path == Path::new("desktop").join("a.lnk")
        ));
    }

    fn reported(instance: &Instance) -> serde_json::Value {
        serde_json::to_value(instance).expect("JSON")
    }

    #[test]
    fn gets_the_matching_files() {
        let fake = Fake::holding(&["a.lnk", "b.lnk"]);
        let result = FilePurge::new(&fake).get(&desktop()).expect("get");
        assert_eq!(
            reported(&result)["files"],
            serde_json::json!(["a.lnk", "b.lnk"])
        );
    }

    #[test]
    fn tests_a_directory_holding_a_match_as_out_of_state() {
        let fake = Fake::holding(&["a.lnk"]);
        let in_desired_state = FilePurge::new(&fake)
            .test(&desktop())
            .expect("test")
            .in_desired_state;
        assert!(!in_desired_state);
    }

    #[test]
    fn tests_a_directory_without_matches_as_in_state() {
        let fake = Fake::default();
        let in_desired_state = FilePurge::new(&fake)
            .test(&desktop())
            .expect("test")
            .in_desired_state;
        assert!(in_desired_state);
    }

    #[test]
    fn reports_the_files_left_after_set() {
        let fake = Fake {
            refusing: Some(("a.lnk", ErrorKind::PermissionDenied)),
            ..Fake::holding(&["a.lnk", "b.lnk"])
        };
        let result = FilePurge::new(&fake).set(&desktop()).expect("set");
        assert_eq!(reported(&result)["files"], serde_json::json!(["a.lnk"]));
    }

    #[test]
    fn reports_nothing_it_deletes() {
        let fake = Fake::holding(&["a.lnk"]);
        FilePurge::new(&fake).set(&desktop()).expect("set");
        assert_eq!(*fake.warnings.borrow(), []);
    }
}
