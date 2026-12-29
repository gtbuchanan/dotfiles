//! The `Dotfiles/SymlinkList` resource's shell: it reads the source and the
//! directory of links, and creates and removes the links `plan` names, all
//! through `Effects`.

use super::effects::Effects;
use super::instance::Instance;
use super::{Plan, Warning, plan};
use crate::error::Error;
use dotfiles_dsc_resource::{Manifest, Resource};

/// The resource: a directory of links into a source, as `Instance`
/// describes, reaching both through `effects`.
pub struct SymlinkList<E> {
    effects: E,
}

impl<E: Effects> SymlinkList<E> {
    /// The resource, acting through `effects`.
    pub fn new(effects: E) -> Self {
        Self { effects }
    }

    /// The children of `instance`'s source to link: its directories,
    /// holding the marker where one is given.
    ///
    /// # Errors
    ///
    /// When the source exists but can't be read.
    fn children(&self, instance: &Instance) -> Result<Vec<String>, Error> {
        Ok(self
            .effects
            .entries(&instance.source)?
            .into_iter()
            .filter(|name| {
                let dir = instance.source.join(name);
                self.effects.is_dir(&dir)
                    && instance
                        .marker
                        .as_ref()
                        .is_none_or(|marker| self.effects.is_file(&dir.join(marker)))
            })
            .collect())
    }

    /// What `instance`'s directory of links needs now.
    ///
    /// # Errors
    ///
    /// When either directory, or an entry of the links, can't be read.
    fn plan(&self, instance: &Instance) -> Result<Plan, Error> {
        let entries = self
            .effects
            .entries(&instance.path)?
            .into_iter()
            .map(|name| {
                self.effects
                    .find(&instance.path.join(&name))
                    .map(|found| (name, found))
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(plan(&instance.source, &self.children(instance)?, &entries))
    }
}

impl<E: Effects> Resource for SymlinkList<E> {
    type Instance = Instance;
    type Error = Error;

    fn get(&self, instance: &Instance) -> Result<Instance, Error> {
        Ok(instance.report(self.plan(instance)?, false))
    }

    fn test(&self, instance: &Instance) -> Result<Instance, Error> {
        Ok(instance.report(self.plan(instance)?, true))
    }

    fn set(&self, instance: &Instance) -> Result<Instance, Error> {
        let needed = self.plan(instance)?;
        for name in &needed.missing {
            self.effects
                .create(&instance.path.join(name), &instance.source.join(name))?;
        }
        for name in &needed.stale {
            self.effects.remove(&instance.path.join(name))?;
        }
        for name in &needed.blocked {
            self.effects.warn(&Warning::NameTaken {
                link: instance.path.join(name),
                source: instance.source.clone(),
            });
        }
        Ok(instance.report(self.plan(instance)?, false))
    }
}

impl<E: Effects> Manifest for SymlinkList<E> {
    const TYPE: &'static str = "Dotfiles/SymlinkList";
    const DESCRIPTION: &'static str = "A directory holding one symbolic link per qualifying child of a source directory, pruning the links into the source whose child is gone.";
    const HANDLES_EXIST: bool = false;
    const IMPLEMENTS_PRETEST: bool = true;
}

#[cfg(test)]
mod tests {
    use super::SymlinkList;
    use crate::Found;
    use crate::error::Error;
    use crate::list::Warning;
    use crate::list::effects::Effects;
    use crate::list::instance::Instance;
    use dotfiles_dsc_resource::Resource;
    use serde_json::{Value, json};
    use std::cell::RefCell;
    use std::collections::{BTreeMap, BTreeSet};
    use std::io;
    use std::path::{Path, PathBuf};

    const SOURCE: &str = "/skills";
    const LINKS: &str = "/agents";

    /// The source's child directories, the marker files among them, and the
    /// directory of links, all held in memory.
    #[derive(Default)]
    struct Fake {
        /// Children of the source that are directories.
        dirs: BTreeSet<String>,
        /// Children of the source that are plain files.
        files: BTreeSet<String>,
        /// Children holding the marker.
        marked: BTreeSet<String>,
        /// The directory of links, by entry name.
        links: RefCell<BTreeMap<String, Found>>,
        /// Whether `create` fails.
        failing: bool,
        warnings: RefCell<Vec<Warning>>,
    }

    impl Fake {
        fn with_children(children: &[&str]) -> Self {
            let names: BTreeSet<String> = children.iter().map(|&name| name.to_owned()).collect();
            Self {
                dirs: names.clone(),
                marked: names,
                ..Self::default()
            }
        }

        fn linking(self, name: &str, found: Found) -> Self {
            self.links.borrow_mut().insert(name.to_owned(), found);
            self
        }

        fn found(&self, name: &str) -> Option<Found> {
            self.links.borrow().get(name).map(copy)
        }
    }

    fn copy(found: &Found) -> Found {
        match found {
            Found::Missing => Found::Missing,
            Found::Symlink(target) => Found::Symlink(target.clone()),
            Found::Other => Found::Other,
        }
    }

    fn name_in(path: &Path, dir: &str) -> Option<String> {
        path.strip_prefix(dir)
            .ok()
            .map(|name| name.to_string_lossy().into_owned())
    }

    impl crate::effects::Effects for &Fake {
        fn find(&self, path: &Path) -> Result<Found, Error> {
            let name = name_in(path, LINKS).expect("a link's path");
            Ok(self.found(&name).unwrap_or(Found::Missing))
        }

        fn create(&self, path: &Path, target: &Path) -> Result<(), Error> {
            if self.failing {
                return Err(Error::StagedLinkUnwritable {
                    path: path.to_owned(),
                    source: io::ErrorKind::PermissionDenied.into(),
                });
            }
            let name = name_in(path, LINKS).expect("a link's path");
            self.links
                .borrow_mut()
                .insert(name, Found::Symlink(target.to_path_buf()));
            Ok(())
        }

        fn remove(&self, path: &Path) -> Result<(), Error> {
            let name = name_in(path, LINKS).expect("a link's path");
            self.links.borrow_mut().remove(&name);
            Ok(())
        }
    }

    impl Effects for &Fake {
        fn entries(&self, dir: &Path) -> Result<Vec<String>, Error> {
            Ok(if dir == Path::new(SOURCE) {
                self.dirs.iter().chain(&self.files).cloned().collect()
            } else {
                self.links.borrow().keys().cloned().collect()
            })
        }

        fn is_dir(&self, path: &Path) -> bool {
            name_in(path, SOURCE).is_some_and(|name| self.dirs.contains(&name))
        }

        fn is_file(&self, path: &Path) -> bool {
            path.parent()
                .and_then(|child| name_in(child, SOURCE))
                .is_some_and(|name| self.marked.contains(&name))
                && path.file_name().is_some_and(|file| file == "SKILL.md")
        }

        fn warn(&self, warning: &Warning) {
            self.warnings.borrow_mut().push(warning.clone());
        }
    }

    fn instance(marker: Option<&str>) -> Instance {
        let mut value = json!({"source": SOURCE, "path": LINKS});
        if let Some(marker) = marker {
            value["marker"] = marker.into();
        }
        serde_json::from_value(value).expect("an instance")
    }

    fn reported(instance: &Instance) -> Value {
        serde_json::to_value(instance).expect("JSON")
    }

    fn into_source(name: &str) -> Found {
        Found::Symlink(Path::new(SOURCE).join(name))
    }

    #[test]
    fn gets_each_unlinked_child_as_missing() {
        let fake = Fake::with_children(&["deploy", "review"]);
        let result = SymlinkList::new(&fake).get(&instance(None)).expect("get");
        assert_eq!(reported(&result)["missing"], json!(["deploy", "review"]));
    }

    #[test]
    fn leaves_a_child_without_the_marker_out() {
        let fake = Fake {
            marked: BTreeSet::new(),
            ..Fake::with_children(&["notes"])
        };
        let result = SymlinkList::new(&fake)
            .get(&instance(Some("SKILL.md")))
            .expect("get");
        assert_eq!(reported(&result)["missing"], json!([]));
    }

    #[test]
    fn leaves_a_file_in_the_source_out() {
        let fake = Fake {
            files: ["README.md".to_owned()].into(),
            ..Fake::default()
        };
        let result = SymlinkList::new(&fake).get(&instance(None)).expect("get");
        assert_eq!(reported(&result)["missing"], json!([]));
    }

    #[test]
    fn gets_without_reporting_the_desired_state() {
        let fake = Fake::default();
        let result = SymlinkList::new(&fake).get(&instance(None)).expect("get");
        assert_eq!(reported(&result).get("_inDesiredState"), None);
    }

    #[test]
    fn tests_a_directory_with_a_child_missing_as_out_of_state() {
        let fake = Fake::with_children(&["deploy"]);
        let result = SymlinkList::new(&fake).test(&instance(None)).expect("test");
        assert_eq!(reported(&result)["_inDesiredState"], json!(false));
    }

    #[test]
    fn sets_a_link_for_each_missing_child() {
        let fake = Fake::with_children(&["deploy"]);
        SymlinkList::new(&fake).set(&instance(None)).expect("set");
        assert_eq!(fake.found("deploy"), Some(into_source("deploy")));
    }

    #[test]
    fn sets_by_removing_a_stale_link() {
        let fake = Fake::default().linking("retired", into_source("retired"));
        SymlinkList::new(&fake).set(&instance(None)).expect("set");
        assert_eq!(fake.found("retired"), None);
    }

    #[test]
    fn warns_of_a_blocked_name() {
        let fake = Fake::with_children(&["deploy"]).linking("deploy", Found::Other);
        SymlinkList::new(&fake).set(&instance(None)).expect("set");
        assert_eq!(
            *fake.warnings.borrow(),
            [Warning::NameTaken {
                link: Path::new(LINKS).join("deploy"),
                source: PathBuf::from(SOURCE),
            }]
        );
    }

    #[test]
    fn reports_the_directory_as_set_left_it() {
        let fake = Fake::with_children(&["deploy"]);
        let result = SymlinkList::new(&fake).set(&instance(None)).expect("set");
        assert_eq!(reported(&result)["links"], json!(["deploy"]));
    }

    #[test]
    fn fails_to_set_when_a_link_cannot_be_created() {
        let fake = Fake {
            failing: true,
            ..Fake::with_children(&["deploy"])
        };
        assert!(matches!(
            SymlinkList::new(&fake).set(&instance(None)),
            Err(Error::StagedLinkUnwritable { path, .. }) if path == Path::new(LINKS).join("deploy")
        ));
    }
}
