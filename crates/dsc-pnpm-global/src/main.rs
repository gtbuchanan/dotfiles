//! `dsc-pnpm-global`: the `Dotfiles/PnpmGlobal` DSC resource, which keeps a
//! list of pnpm global packages installed at pinned versions, or absent. dsc
//! runs it per instance as `get`, `test` or `set`, passing the instance as
//! JSON; see dsc-pnpm-global.dsc.resource.json beside this crate's manifest.

use dotfiles_dsc_pnpm_global::{
    Package, Pinned, Wanted, add_args, configured, installed, outdated, present, remove_args,
    search_path, wanted,
};
use dotfiles_dsc_resource::Resource;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Output};

/// One instance of the resource, as dsc passes it and as it's reported back.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Instance {
    /// Each with its version, or by name alone where `_exist` is false.
    packages: Vec<Package>,
    /// Whether the packages are kept installed or uninstalled. Reported
    /// false once none of an absent instance's packages are installed.
    #[serde(rename = "_exist", default = "yes", skip_serializing_if = "is_true")]
    exist: bool,
    /// The object pnpm keeps as `globalPackagesConfig`, set whole.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    config: Option<Value>,
    /// The global pnpmfile every install wires in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pnpmfile: Option<String>,
    /// pnpm's home, handed to it as `PNPM_HOME` with its `bin` put last on
    /// PATH, which `pnpm add -g` refuses to run without.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pnpm_home: Option<String>,
    /// Reported, never asked for: the packages not at their pinned version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    outdated: Option<Vec<String>>,
    /// Reported, never asked for: the absent packages installed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    present: Option<Vec<String>>,
    /// Reported, never asked for: whether pnpm holds `config`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    configured: Option<bool>,
    #[serde(
        rename = "_inDesiredState",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    in_desired_state: Option<bool>,
}

/// What pnpm holds now, against what an instance asks for.
struct Observed {
    outdated: Vec<Pinned>,
    present: Vec<String>,
    configured: bool,
}

impl Observed {
    fn settled(&self) -> bool {
        self.outdated.is_empty() && self.present.is_empty() && self.configured
    }
}

impl Instance {
    /// A pnpm command, with `pnpm_home` in its environment when given. pnpm
    /// is found through PATH as `which` resolves it, so a `pnpm.cmd` or
    /// `pnpm.exe` serves on Windows.
    fn pnpm(&self) -> Result<Command, String> {
        let inherited: Vec<PathBuf> =
            std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).collect();
        let search = search_path(self.pnpm_home.as_deref().map(Path::new), &inherited);
        let path: OsString = std::env::join_paths(&search)
            .map_err(|error| format!("couldn't build PATH: {error}"))?;
        let cwd = std::env::current_dir().map_err(|error| error.to_string())?;
        let program = which::which_in("pnpm", Some(&path), cwd)
            .map_err(|error| format!("couldn't find pnpm: {error}"))?;
        let mut command = Command::new(program);
        if let Some(home) = &self.pnpm_home {
            command.env("PNPM_HOME", home).env("PATH", &path);
        }
        Ok(command)
    }

    /// Runs pnpm with `args`, keeping its output off this process's stdout,
    /// which dsc reads as the result.
    fn run(&self, args: &[String]) -> Result<Output, String> {
        let output = self
            .pnpm()?
            .args(args)
            .output()
            .map_err(|error| format!("couldn't run pnpm: {error}"))?;
        if output.status.success() {
            Ok(output)
        } else {
            Err(format!(
                "pnpm {} failed: {}",
                args.join(" "),
                String::from_utf8_lossy(&output.stderr).trim()
            ))
        }
    }

    fn observe(&self) -> Result<Observed, String> {
        if !self.exist && (self.config.is_some() || self.pnpmfile.is_some()) {
            return Err(
                "config and pnpmfile serve installs, which _exist false has none of".to_owned(),
            );
        }
        let wanted = wanted(&self.packages, self.exist)?;
        let listing = self.run(&strings(&["ls", "-g", "--json", "--depth", "0"]))?;
        let installed = installed(&String::from_utf8_lossy(&listing.stdout))?;
        let (outdated, present) = match &wanted {
            Wanted::Pinned(pinned) => (outdated(pinned, &installed), Vec::new()),
            Wanted::Absent(names) => (Vec::new(), present(names, &installed)),
        };
        let configured = match &self.config {
            None => true,
            Some(config) => {
                let held = self.run(&strings(&[
                    "config",
                    "get",
                    "-g",
                    "--json",
                    "globalPackagesConfig",
                ]))?;
                configured(&String::from_utf8_lossy(&held.stdout), config)?
            }
        };
        Ok(Observed {
            outdated,
            present,
            configured,
        })
    }

    /// This instance as pnpm holds it now.
    fn report(&self, observed: &Observed, in_desired_state: Option<bool>) -> Instance {
        Instance {
            packages: self.packages.clone(),
            config: self.config.clone(),
            pnpmfile: self.pnpmfile.clone(),
            pnpm_home: self.pnpm_home.clone(),
            exist: self.exist || !observed.present.is_empty(),
            outdated: self.exist.then(|| {
                observed
                    .outdated
                    .iter()
                    .map(|package| package.name.clone())
                    .collect()
            }),
            present: (!self.exist).then(|| observed.present.clone()),
            configured: self.config.as_ref().map(|_| observed.configured),
            in_desired_state,
        }
    }
}

const fn yes() -> bool {
    true
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes a reference"
)]
const fn is_true(value: &bool) -> bool {
    *value
}

fn strings(args: &[&str]) -> Vec<String> {
    args.iter().map(|&arg| arg.to_owned()).collect()
}

/// The resource: a list of pnpm globals at pinned versions, as `Instance`
/// describes.
struct PnpmGlobal;

impl Resource for PnpmGlobal {
    type Instance = Instance;

    fn get(&self, instance: &Instance) -> Result<Instance, String> {
        Ok(instance.report(&instance.observe()?, None))
    }

    fn test(&self, instance: &Instance) -> Result<Instance, String> {
        let observed = instance.observe()?;
        Ok(instance.report(&observed, Some(observed.settled())))
    }

    fn set(&self, instance: &Instance) -> Result<Instance, String> {
        let before = instance.observe()?;
        if before.settled() {
            return Ok(instance.report(&before, None));
        }
        /* The config goes first: it holds the build permissions an install
         * checks. pnpm refuses a dotted key path in `config set`, so the
         * object goes whole. */
        if let (Some(config), false) = (&instance.config, before.configured) {
            instance.run(&[
                "config".to_owned(),
                "set".to_owned(),
                "-g".to_owned(),
                "--json".to_owned(),
                "globalPackagesConfig".to_owned(),
                config.to_string(),
            ])?;
        }
        if !before.present.is_empty() {
            instance.run(&remove_args(&before.present))?;
        }
        if !before.outdated.is_empty() {
            instance.run(&add_args(instance.pnpmfile.as_deref(), &before.outdated))?;
        }
        let after = instance.observe()?;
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
        Ok(instance.report(&after, None))
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run("dsc-pnpm-global", &PnpmGlobal)
}
