//! The `Dotfiles/WinGetPackage` resource's shell: it asks winget which
//! packages are installed, and imports or uninstalls the rest, all through
//! `Effects`.

use crate::effects::Effects;
use crate::error::Error;
use crate::event::Event;
use crate::instance::Instance;
use crate::{
    Unsettled, WINGET, exported, ids, import_document, installed, listed, plan, source_details,
    uninstalls, unsettled,
};
use dotfiles_dsc_resource::{Resource, Tested};

/// The resource: a list of winget packages kept installed or absent, as
/// `Instance` describes, reaching winget through `effects`.
pub struct WinGetPackage<E> {
    effects: E,
}

impl<E: Effects> WinGetPackage<E> {
    /// The resource, acting through `effects`.
    pub fn new(effects: E) -> Self {
        Self { effects }
    }

    /// The packages of `instance` winget doesn't hold as asked. Only the
    /// winget source has an export to read; another source asks per
    /// package, as a failed or unreadable export does.
    ///
    /// # Errors
    ///
    /// When a package's `winget list` fails.
    fn observe(&self, instance: &Instance) -> Result<Unsettled, Error> {
        let exported = (instance.source == WINGET)
            .then(|| self.effects.export())
            .flatten()
            .and_then(|json| exported(&json).ok());
        unsettled(&instance.packages, instance.exist.0, |id| {
            installed(id, exported.as_ref(), |id| {
                let (code, printed) = self.effects.list(id, &instance.source)?;
                listed(code, &printed)
            })
        })
    }
}

impl<E: Effects> Resource for WinGetPackage<E> {
    type Instance = Instance;
    type Error = Error;

    const TYPE: &'static str = "Dotfiles/WinGetPackage";
    const DESCRIPTION: &'static str = "A list of winget packages from one source, the missing ones installed through one winget import, at a pinned version where one is given, or, where _exist is false, each installed one removed through winget uninstall. Presence only: it never upgrades a package.";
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

    /* dsc skips `test` for a resource that implements its own pretest, so
     * this runs on every apply: a list already held starts no install. */
    fn set(&self, instance: &Instance) -> Result<Instance, Error> {
        let before = self.observe(instance)?;
        if before.is_settled() {
            return Ok(instance.report(&before));
        }
        /* The import file's schema requires the source in full, as `winget
         * source export` reports it. */
        let packages = ids(&before);
        if let Unsettled::Missing(missing) = &before {
            let printed = self.effects.sources()?;
            let details = source_details(&printed, &instance.source)?;
            self.effects.report(Event::Installing { packages });
            self.effects.import(&import_document(&details, missing))?;
        } else {
            self.effects.report(Event::Uninstalling { packages });
        }
        for args in uninstalls(&before, &instance.source) {
            self.effects.run(&args)?;
        }
        let after = self.observe(instance)?;
        let reported = instance.report(&after);
        plan::verify(after)?;
        Ok(reported)
    }
}

#[cfg(test)]
mod tests {
    use super::WinGetPackage;
    use crate::effects::Effects;
    use crate::error::Error;
    use crate::event::Event;
    use crate::fixtures::{instance, reported};
    use crate::{Package, Unsettled};
    use dotfiles_dsc_resource::Resource;
    use serde_json::{Value, json};
    use std::cell::{Cell, RefCell};
    use std::collections::BTreeSet;

    /// `winget list`'s exit code when nothing installed matches.
    const NOTHING_INSTALLED: i32 = 0x8A15_0014_u32.cast_signed();

    /// What `winget source export` prints for the winget source.
    const SOURCES: &str = r#"{"Arg":"https://cdn.winget.microsoft.com/cache","Data":"","Explicit":false,"Identifier":"Microsoft.Winget.Source_8wekyb3d8bbwe","Name":"winget","Priority":0,"Type":"Microsoft.PreIndexed.Package"}"#;

    /// What `import` and `run` do with the change they're asked for.
    #[derive(Clone, Copy, Default, PartialEq, Eq)]
    enum Changes {
        /// Make it.
        #[default]
        Apply,
        /// Succeed without making it.
        Ignore,
        /// Fail.
        Fail,
    }

    /// winget's installed packages held in memory, which `import` adds to
    /// and an uninstall removes from.
    #[derive(Default)]
    struct Fake {
        installed: RefCell<BTreeSet<String>>,
        /// Whether `export` writes the installed packages, or fails.
        exporting: bool,
        /// Whether `winget list` exits with an unknown code.
        list_failing: bool,
        changes: Changes,
        exports: Cell<usize>,
        lists: Cell<usize>,
        imports: RefCell<Vec<Value>>,
        runs: RefCell<Vec<Vec<String>>>,
        events: RefCell<Vec<Event>>,
    }

    impl Fake {
        fn holding(ids: &[&str]) -> Self {
            Self {
                installed: RefCell::new(ids.iter().map(|&id| id.to_owned()).collect()),
                ..Self::default()
            }
        }
    }

    impl Effects for &Fake {
        fn report(&self, event: Event) {
            self.events.borrow_mut().push(event);
        }

        fn export(&self) -> Option<String> {
            self.exports.set(self.exports.get() + 1);
            self.exporting.then(|| {
                let packages: Vec<Value> = self
                    .installed
                    .borrow()
                    .iter()
                    .map(|id| json!({"PackageIdentifier": id}))
                    .collect();
                json!({"Sources": [{"Packages": packages}]}).to_string()
            })
        }

        fn list(&self, id: &str, _: &str) -> Result<(Option<i32>, String), Error> {
            self.lists.set(self.lists.get() + 1);
            if self.list_failing {
                return Ok((Some(1), "boom".to_owned()));
            }
            let held = self.installed.borrow().contains(id);
            Ok((
                Some(if held { 0 } else { NOTHING_INSTALLED }),
                String::new(),
            ))
        }

        fn sources(&self) -> Result<String, Error> {
            Ok(SOURCES.to_owned())
        }

        fn import(&self, document: &str) -> Result<(), Error> {
            let document: Value = serde_json::from_str(document).expect("an import document");
            self.imports.borrow_mut().push(document.clone());
            if self.changes == Changes::Fail {
                return Err(Error::WingetFailed {
                    args: vec!["import".to_owned()],
                    printed: "winget import failed".to_owned(),
                });
            }
            if self.changes == Changes::Apply {
                for package in document["Sources"][0]["Packages"]
                    .as_array()
                    .expect("packages")
                {
                    let id = package["PackageIdentifier"].as_str().expect("an ID");
                    self.installed.borrow_mut().insert(id.to_owned());
                }
            }
            Ok(())
        }

        fn run(&self, args: &[String]) -> Result<(), Error> {
            self.runs.borrow_mut().push(args.to_vec());
            if self.changes == Changes::Fail {
                return Err(Error::WingetFailed {
                    args: args.to_vec(),
                    printed: "winget uninstall failed".to_owned(),
                });
            }
            if self.changes == Changes::Apply
                && let [verb, flag, id, ..] = args
                && verb == "uninstall"
                && flag == "--id"
            {
                self.installed.borrow_mut().remove(id);
            }
            Ok(())
        }
    }

    fn git() -> crate::instance::Instance {
        instance(json!({"packages": ["Git.Git"]}))
    }

    #[test]
    fn gets_a_package_winget_lists_missing() {
        let fake = Fake::default();
        let result = WinGetPackage::new(&fake).get(&git()).expect("get");
        assert_eq!(reported(&result)["missing"], json!(["Git.Git"]));
    }

    #[test]
    fn reads_an_export_instead_of_listing() {
        let fake = Fake {
            exporting: true,
            ..Fake::holding(&["Git.Git"])
        };
        WinGetPackage::new(&fake).test(&git()).expect("test");
        assert_eq!(fake.lists.get(), 0);
    }

    #[test]
    fn asks_after_a_store_package_without_an_export() {
        let fake = Fake::holding(&["9NRSP6BRXBZQ"]);
        let store = instance(json!({"packages": ["9NRSP6BRXBZQ"], "source": "msstore"}));
        WinGetPackage::new(&fake).test(&store).expect("test");
        assert_eq!(fake.exports.get(), 0);
    }

    #[test]
    fn fails_when_winget_list_fails() {
        let fake = Fake {
            list_failing: true,
            ..Fake::default()
        };
        assert!(WinGetPackage::new(&fake).test(&git()).is_err());
    }

    #[test]
    fn tests_an_installed_list_as_in_state() {
        let fake = Fake::holding(&["Git.Git"]);
        let in_desired_state = WinGetPackage::new(&fake)
            .test(&git())
            .expect("test")
            .in_desired_state;
        assert!(in_desired_state);
    }

    #[test]
    fn tests_a_missing_package_as_out_of_state() {
        let fake = Fake::default();
        let in_desired_state = WinGetPackage::new(&fake)
            .test(&git())
            .expect("test")
            .in_desired_state;
        assert!(!in_desired_state);
    }

    #[test]
    fn sets_an_installed_list_without_importing() {
        let fake = Fake::holding(&["Git.Git"]);
        WinGetPackage::new(&fake).set(&git()).expect("set");
        assert_eq!(fake.imports.borrow().len(), 0);
    }

    #[test]
    fn imports_only_the_missing_packages_from_the_named_source() {
        let fake = Fake::holding(&["jqlang.jq"]);
        let both = instance(json!({"packages": ["jqlang.jq", "Git.Git"]}));
        WinGetPackage::new(&fake).set(&both).expect("set");
        let imports = fake.imports.borrow();
        assert_eq!(
            (
                &imports[0]["Sources"][0]["Packages"],
                &imports[0]["Sources"][0]["SourceDetails"]["Name"],
            ),
            (&json!([{"PackageIdentifier": "Git.Git"}]), &json!("winget"))
        );
    }

    #[test]
    fn uninstalls_an_absent_package_installed() {
        let fake = Fake::holding(&["Git.Git"]);
        let absent = instance(json!({"packages": ["Git.Git"], "_exist": false}));
        let result = WinGetPackage::new(&fake).set(&absent).expect("set");
        assert_eq!(reported(&result)["_exist"], json!(false));
    }

    #[test]
    fn reports_the_list_as_winget_leaves_it() {
        let fake = Fake::default();
        let result = WinGetPackage::new(&fake).set(&git()).expect("set");
        assert_eq!(reported(&result)["missing"], json!([]));
    }

    #[test]
    fn fails_to_set_when_the_import_fails() {
        let fake = Fake {
            changes: Changes::Fail,
            ..Fake::default()
        };
        assert!(matches!(
            WinGetPackage::new(&fake).set(&git()),
            Err(Error::WingetFailed { printed, .. }) if printed == "winget import failed"
        ));
    }

    #[test]
    fn fails_to_set_when_an_uninstall_fails() {
        let fake = Fake {
            changes: Changes::Fail,
            ..Fake::holding(&["Git.Git"])
        };
        let absent = instance(json!({"packages": ["Git.Git"], "_exist": false}));
        assert!(matches!(
            WinGetPackage::new(&fake).set(&absent),
            Err(Error::WingetFailed { printed, .. }) if printed == "winget uninstall failed"
        ));
    }

    #[test]
    fn fails_to_set_when_the_import_leaves_a_package_missing() {
        let fake = Fake {
            changes: Changes::Ignore,
            ..Fake::default()
        };
        assert!(matches!(
            WinGetPackage::new(&fake).set(&git()),
            Err(Error::Unsettled(Unsettled::Missing(packages)))
                if packages == [Package::Id("Git.Git".to_owned())]
        ));
    }

    #[test]
    fn reports_installing_the_missing_packages() {
        let fake = Fake::holding(&["jqlang.jq"]);
        let both = instance(json!({"packages": ["jqlang.jq", "Git.Git"]}));
        WinGetPackage::new(&fake).set(&both).expect("set");
        assert_eq!(
            *fake.events.borrow(),
            [Event::Installing {
                packages: vec!["Git.Git".to_owned()]
            }]
        );
    }

    #[test]
    fn reports_uninstalling_the_present_packages() {
        let fake = Fake::holding(&["Git.Git"]);
        let absent = instance(json!({"packages": ["Git.Git"], "_exist": false}));
        WinGetPackage::new(&fake).set(&absent).expect("set");
        assert_eq!(
            *fake.events.borrow(),
            [Event::Uninstalling {
                packages: vec!["Git.Git".to_owned()]
            }]
        );
    }

    #[test]
    fn reports_nothing_when_the_list_is_settled() {
        let fake = Fake::holding(&["Git.Git"]);
        WinGetPackage::new(&fake).set(&git()).expect("set");
        assert_eq!(*fake.events.borrow(), []);
    }
}
