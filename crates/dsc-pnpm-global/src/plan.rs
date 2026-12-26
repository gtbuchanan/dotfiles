//! What the resource decides about an instance, as pure functions of what
//! pnpm answered: what pnpm holds against what the instance asks for, which
//! pnpm commands `set` runs, and whether they left the desired state.

use crate::instance::Instance;
use crate::{Pinned, Wanted, add_args, configured, installed, outdated, present, remove_args};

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
pub(crate) fn wanted(instance: &Instance) -> Result<Wanted, String> {
    if !instance.exist && (instance.config.is_some() || instance.pnpmfile.is_some()) {
        return Err(
            "config and pnpmfile serve installs, which _exist false has none of".to_owned(),
        );
    }
    crate::wanted(&instance.packages, instance.exist)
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
) -> Result<Observed, String> {
    let installed = installed(listing)?;
    let (outdated, present) = match wanted {
        Wanted::Pinned(pinned) => (outdated(pinned, &installed), Vec::new()),
        Wanted::Absent(names) => (Vec::new(), present(names, &installed)),
    };
    let configured = match (&instance.config, held) {
        (None, _) => true,
        (Some(config), Some(held)) => configured(held, config)?,
        (Some(_), None) => return Err("globalPackagesConfig wasn't read".to_owned()),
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
pub(crate) fn verify(after: &Observed) -> Result<(), String> {
    if !after.configured {
        return Err("pnpm doesn't hold the globalPackagesConfig just set".to_owned());
    }
    if !after.present.is_empty() {
        return Err(format!(
            "pnpm remove left {} installed",
            after.present.join(" ")
        ));
    }
    if !after.outdated.is_empty() {
        let names: Vec<&str> = after
            .outdated
            .iter()
            .map(|package| package.name.as_str())
            .collect();
        return Err(format!(
            "pnpm add left {} off its pinned version",
            names.join(" ")
        ));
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
        exist: instance.exist || !observed.present.is_empty(),
        outdated: instance.exist.then(|| {
            observed
                .outdated
                .iter()
                .map(|package| package.name.clone())
                .collect()
        }),
        present: (!instance.exist).then(|| observed.present.clone()),
        configured: instance.config.as_ref().map(|_| observed.configured),
        in_desired_state,
    }
}

fn strings(args: &[&str]) -> Vec<String> {
    args.iter().map(|&arg| arg.to_owned()).collect()
}
