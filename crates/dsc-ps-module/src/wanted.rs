//! What an instance asks for, and how far the installed modules are from it.

use crate::error::Error;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// A module pinned to one version.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Module {
    /// The module's name, cased as the feed publishes it.
    #[schemars(length(min = 1))]
    pub name: String,
    /// The exact version to install.
    #[schemars(length(min = 1))]
    pub version: String,
}

/// Where `Install-PSResource -Scope CurrentUser` puts modules outside
/// Windows. `PSResourceGet` builds this path from `HOME` and ignores
/// `XDG_DATA_HOME`, though PowerShell's own module path follows it.
#[must_use]
pub fn unix_module_root(home: &Path) -> PathBuf {
    home.join(".local")
        .join("share")
        .join("powershell")
        .join("Modules")
}

/// Where the record of `module` sits under the module root `root`.
#[must_use]
pub fn record_path(root: &Path, module: &Module) -> PathBuf {
    root.join(&module.name)
        .join(&module.version)
        .join("PSGetModuleInfo.xml")
}

/// The modules of `modules` that `installed` says aren't, in list order.
#[must_use]
pub fn missing(modules: &[Module], installed: impl Fn(&Module) -> bool) -> Vec<Module> {
    modules
        .iter()
        .filter(|module| !installed(module))
        .cloned()
        .collect()
}

/// The names of `dependencies` that `modules` doesn't list, matched without
/// regard to case as PowerShell matches module names.
#[must_use]
pub fn uncovered(dependencies: &[String], modules: &[Module]) -> Vec<String> {
    dependencies
        .iter()
        .filter(|dependency| {
            !modules
                .iter()
                .any(|module| module.name.eq_ignore_ascii_case(dependency))
        })
        .cloned()
        .collect()
}

/// Refuses `module` while it depends on a module `installing` doesn't name.
/// `installing` is what this run installs, not the whole list:
/// `Install-PSResource` resolves dependencies only from the packages
/// downloaded for it, so even a dependency installed already is out of reach.
///
/// # Errors
///
/// Names the module and the dependencies this run doesn't install.
pub fn require_dependencies(
    module: &Module,
    dependencies: &[String],
    installing: &[Module],
) -> Result<(), Error> {
    let uncovered = uncovered(dependencies, installing);
    if uncovered.is_empty() {
        Ok(())
    } else {
        Err(Error::DependenciesUncovered {
            module: module.name.clone(),
            dependencies: uncovered,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Module, missing, record_path, require_dependencies, uncovered, unix_module_root};
    use crate::error::Error;
    use std::path::Path;

    fn module(name: &str, version: &str) -> Module {
        Module {
            name: name.to_owned(),
            version: version.to_owned(),
        }
    }

    #[test]
    fn keeps_modules_under_local_share() {
        assert_eq!(
            unix_module_root(Path::new("/home/me")),
            Path::new("/home/me/.local/share/powershell/Modules")
        );
    }

    #[test]
    fn finds_the_record_in_the_version_directory() {
        assert_eq!(
            record_path(Path::new("/m"), &module("posh-git", "1.1.0")),
            Path::new("/m/posh-git/1.1.0/PSGetModuleInfo.xml")
        );
    }

    #[test]
    fn lists_the_modules_not_installed_in_order() {
        let modules = [module("b", "1"), module("a", "1"), module("c", "1")];
        assert_eq!(
            missing(&modules, |module| module.name == "a"),
            [module("b", "1"), module("c", "1")]
        );
    }

    #[test]
    fn covers_a_dependency_listed_under_other_casing() {
        assert_eq!(
            uncovered(
                &["az.accounts".to_owned()],
                &[module("Az.Accounts", "3.0.0")]
            ),
            Vec::<String>::new()
        );
    }

    #[test]
    fn names_a_dependency_the_list_lacks() {
        assert_eq!(
            uncovered(
                &["Az.Accounts".to_owned(), "Az.Advisor".to_owned()],
                &[module("Az.Accounts", "3.0.0")]
            ),
            ["Az.Advisor"]
        );
    }

    #[test]
    fn accepts_a_module_whose_dependencies_the_run_installs() {
        let modules = [
            module("Az.Accounts", "3.0.0"),
            module("Az.Advisor", "2.0.0"),
        ];
        assert_eq!(
            require_dependencies(&modules[1], &["Az.Accounts".to_owned()], &modules).ok(),
            Some(())
        );
    }

    #[test]
    fn refuses_a_module_with_a_dependency_the_run_lacks() {
        let modules = [module("Az.Advisor", "2.0.0")];
        assert!(matches!(
            require_dependencies(&modules[0], &["Az.Accounts".to_owned()], &modules),
            Err(Error::DependenciesUncovered { module, dependencies })
                if module == "Az.Advisor" && dependencies == ["Az.Accounts"]
        ));
    }
}
