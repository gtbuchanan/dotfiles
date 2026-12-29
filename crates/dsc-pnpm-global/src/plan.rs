//! What the resource decides about an instance, as pure functions of what
//! pnpm answered: what pnpm holds against what the instance asks for, which
//! pnpm commands `set` runs, and whether they left the desired state.

use crate::error::Error;
use crate::instance::Instance;
use crate::{Pinned, Wanted, add_args, configured, installed, outdated, present, remove_args};
use dotfiles_dsc_resource::{Exist, InDesiredState};

/// What pnpm holds now, against what an instance asks for.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Observed {
    pub(crate) outdated: Vec<Pinned>,
    pub(crate) present: Vec<String>,
    pub(crate) configured: bool,
}

impl Observed {
    /// Whether pnpm holds what the instance asks for.
    pub(crate) fn settled(&self) -> bool {
        self.outdated.is_empty() && self.present.is_empty() && self.configured
    }
}

/// What `instance` asks pnpm to hold.
///
/// # Errors
///
/// When the instance can't be applied.
pub(crate) fn wanted(instance: &Instance) -> Result<Wanted, Error> {
    if !instance.exist.0 && (instance.config.is_some() || instance.pnpmfile.is_some()) {
        return Err(Error::InstallSettingsOnAbsent);
    }
    crate::wanted(&instance.packages, instance.exist.0)
}

/// The pnpm arguments that list the globals installed.
pub(crate) fn list_args() -> Vec<String> {
    strings(&["ls", "-g", "--json", "--depth", "0"])
}

/// The pnpm arguments that read `globalPackagesConfig`.
pub(crate) fn config_args() -> Vec<String> {
    strings(&["config", "get", "-g", "--json", "globalPackagesConfig"])
}

/// What pnpm holds against `wanted`, from `listing`, what `list_args`
/// printed, and `held`, what `config_args` printed when `instance` gives a
/// config.
///
/// # Errors
///
/// When pnpm's output can't be read, or `instance` gives a config and
/// `held` is missing.
pub(crate) fn observe(
    instance: &Instance,
    wanted: &Wanted,
    listing: &str,
    held: Option<&str>,
) -> Result<Observed, Error> {
    let installed = installed(listing)?;
    let (outdated, present) = match wanted {
        Wanted::Pinned(pinned) => (outdated(pinned, &installed), Vec::new()),
        Wanted::Absent(names) => (Vec::new(), present(names, &installed)),
    };
    let configured = match (&instance.config, held) {
        (None, _) => true,
        (Some(config), Some(held)) => configured(held, config)?,
        (Some(_), None) => return Err(Error::HeldConfigUnread),
    };
    Ok(Observed {
        outdated,
        present,
        configured,
    })
}

/// The pnpm commands `set` runs to bring `before` to what `instance` asks
/// for, in order.
pub(crate) fn steps(instance: &Instance, before: &Observed) -> Vec<Vec<String>> {
    /* The config goes first: it holds the build permissions an install
     * checks. pnpm refuses a dotted key path in `config set`, so the object
     * goes whole. */
    let config = instance
        .config
        .as_ref()
        .filter(|_| !before.configured)
        .map(|config| {
            let mut args = strings(&["config", "set", "-g", "--json", "globalPackagesConfig"]);
            args.push(config.to_string());
            args
        });
    let remove = (!before.present.is_empty()).then(|| remove_args(&before.present));
    let add = (!before.outdated.is_empty())
        .then(|| add_args(instance.pnpmfile.as_deref(), &before.outdated));
    [config, remove, add].into_iter().flatten().collect()
}

/// Rejects `after`, what pnpm holds once `set` ran its steps, unless it's
/// what the instance asks for.
///
/// # Errors
///
/// Naming what pnpm didn't change.
pub(crate) fn verify(after: &Observed) -> Result<(), Error> {
    if !after.configured {
        return Err(Error::ConfigLeftUnset);
    }
    if !after.present.is_empty() {
        return Err(Error::RemoveLeftInstalled {
            names: after.present.clone(),
        });
    }
    if !after.outdated.is_empty() {
        return Err(Error::AddLeftOffPin {
            names: after
                .outdated
                .iter()
                .map(|package| package.name.clone())
                .collect(),
        });
    }
    Ok(())
}

/// `instance` as pnpm holds it, per `observed`, and whether that is its
/// desired state when known.
pub(crate) fn report(
    instance: &Instance,
    observed: &Observed,
    in_desired_state: Option<bool>,
) -> Instance {
    Instance {
        packages: instance.packages.clone(),
        config: instance.config.clone(),
        pnpmfile: instance.pnpmfile.clone(),
        pnpm_home: instance.pnpm_home.clone(),
        exist: Exist(instance.exist.0 || !observed.present.is_empty()),
        outdated: instance.exist.0.then(|| {
            observed
                .outdated
                .iter()
                .map(|package| package.name.clone())
                .collect()
        }),
        present: (!instance.exist.0).then(|| observed.present.clone()),
        configured: instance.config.as_ref().map(|_| observed.configured),
        in_desired_state: in_desired_state.map(InDesiredState),
    }
}

fn strings(args: &[&str]) -> Vec<String> {
    args.iter().map(|&arg| arg.to_owned()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instance::fixtures::{instance, listing, unwanted};
    use serde_json::json;

    const CONFIG: &str = r#"{"permissions":{"tool":{"build":true}}}"#;

    /// What pnpm holds against `instance`, from `listing` and `held`.
    fn observed(instance: &Instance, listing: &str, held: Option<&str>) -> Observed {
        let wanted = wanted(instance).expect("a wanted list");
        observe(instance, &wanted, listing, held).expect("an observation")
    }

    fn pinned(name: &str, version: &str) -> Pinned {
        Pinned {
            name: name.to_owned(),
            version: version.to_owned(),
        }
    }

    fn settled() -> Observed {
        Observed {
            outdated: Vec::new(),
            present: Vec::new(),
            configured: true,
        }
    }

    #[test]
    fn refuses_a_config_on_an_instance_keeping_its_packages_uninstalled() {
        let instance = instance(&json!({
            "packages": [{"name": "tool"}],
            "_exist": false,
            "config": {},
        }));
        assert!(matches!(
            wanted(&instance),
            Err(Error::InstallSettingsOnAbsent)
        ));
    }

    #[test]
    fn finds_a_package_at_another_version_outdated() {
        let instance = instance(&json!({}));
        let observed = observed(&instance, &listing(&[("tool", "0.9.0")]), None);
        assert_eq!(observed.outdated, [pinned("tool", "1.0.0")]);
    }

    #[test]
    fn finds_an_unwanted_package_present() {
        let instance = unwanted();
        let observed = observed(&instance, &listing(&[("tool", "1.0.0")]), None);
        assert_eq!(observed.present, ["tool"]);
    }

    #[test]
    fn finds_a_config_pnpm_holds_configured() {
        let instance = instance(
            &json!({"config": serde_json::from_str::<serde_json::Value>(CONFIG).expect("JSON")}),
        );
        let observed = observed(&instance, &listing(&[]), Some(CONFIG));
        assert!(observed.configured);
    }

    #[test]
    fn finds_a_config_pnpm_holds_otherwise_unconfigured() {
        let instance = instance(&json!({"config": {}}));
        let observed = observed(&instance, &listing(&[]), Some(CONFIG));
        assert!(!observed.configured);
    }

    #[test]
    fn fails_to_observe_a_config_pnpm_wasnt_asked_for() {
        let instance = instance(&json!({"config": {}}));
        let wanted = wanted(&instance).expect("a wanted list");
        assert!(matches!(
            observe(&instance, &wanted, &listing(&[]), None),
            Err(Error::HeldConfigUnread)
        ));
    }

    #[test]
    fn sets_the_config_before_installing() {
        let instance = instance(&json!({"config": {}}));
        let before = Observed {
            outdated: vec![pinned("tool", "1.0.0")],
            configured: false,
            ..settled()
        };
        let firsts: Vec<String> = steps(&instance, &before)
            .into_iter()
            .map(|args| args[0].clone())
            .collect();
        assert_eq!(firsts, ["config", "add"]);
    }

    #[test]
    fn leaves_a_config_pnpm_holds_alone() {
        let instance = instance(&json!({"config": {}}));
        let before = Observed {
            outdated: vec![pinned("tool", "1.0.0")],
            ..settled()
        };
        assert!(
            steps(&instance, &before)
                .iter()
                .all(|args| args[0] != "config")
        );
    }

    #[test]
    fn installs_the_outdated_packages_through_the_pnpmfile() {
        let instance = instance(&json!({"pnpmfile": "/p.cjs"}));
        let before = Observed {
            outdated: vec![pinned("tool", "1.0.0")],
            ..settled()
        };
        assert_eq!(
            steps(&instance, &before),
            [["add", "-g", "--config.global-pnpmfile=/p.cjs", "tool@1.0.0"]]
        );
    }

    #[test]
    fn removes_the_unwanted_packages_installed() {
        let before = Observed {
            present: vec!["tool".to_owned()],
            ..settled()
        };
        assert_eq!(steps(&unwanted(), &before), [["remove", "-g", "tool"]]);
    }

    #[test]
    fn accepts_what_pnpm_holds_once_settled() {
        assert_eq!(verify(&settled()).ok(), Some(()));
    }

    #[test]
    fn rejects_a_package_left_outdated() {
        let after = Observed {
            outdated: vec![pinned("tool", "1.0.0")],
            ..settled()
        };
        assert!(matches!(verify(&after), Err(Error::AddLeftOffPin { names }) if names == ["tool"]));
    }

    #[test]
    fn rejects_a_package_left_installed() {
        let after = Observed {
            present: vec!["tool".to_owned()],
            ..settled()
        };
        assert!(matches!(
            verify(&after),
            Err(Error::RemoveLeftInstalled { names }) if names == ["tool"]
        ));
    }

    #[test]
    fn rejects_a_config_left_unset() {
        let after = Observed {
            configured: false,
            ..settled()
        };
        assert!(matches!(verify(&after), Err(Error::ConfigLeftUnset)));
    }

    #[test]
    fn reports_the_outdated_packages_by_name() {
        let observed = Observed {
            outdated: vec![pinned("tool", "1.0.0")],
            ..settled()
        };
        let report = report(&instance(&json!({})), &observed, None);
        assert_eq!(report.outdated, Some(vec!["tool".to_owned()]));
    }

    #[test]
    fn reports_an_unwanted_instance_existing_while_a_package_is_installed() {
        let observed = Observed {
            present: vec!["tool".to_owned()],
            ..settled()
        };
        assert!(report(&unwanted(), &observed, None).exist.0);
    }

    #[test]
    fn reports_an_unwanted_instance_absent_once_nothing_is_installed() {
        assert!(!report(&unwanted(), &settled(), None).exist.0);
    }
}
