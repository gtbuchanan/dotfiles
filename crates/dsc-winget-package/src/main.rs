//! `dsc-winget-package`: the `Dotfiles/WinGetPackage` DSC resource, which
//! keeps a list of winget packages installed, or absent. dsc runs it per
//! instance as `get`, `test` or `set`, passing the instance as JSON; see
//! dsc-winget-package.dsc.resource.json beside this crate's manifest.

use dotfiles_dsc_resource::Resource;
use dotfiles_dsc_winget_package::{
    Package, Unsettled, exported, ids, import_args, import_document, installed, listed,
    source_details, uninstalls, unsettled,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::process::{Command, ExitCode, Output};

/// The source `winget export` covers, and the one a package comes from when
/// an instance names none.
const WINGET: &str = "winget";

/// One instance of the resource, as dsc passes it and as it's reported back.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Instance {
    /// The package IDs, as winget names them in `source`.
    packages: Vec<Package>,
    /// The source the packages come from.
    #[serde(default = "winget_source")]
    source: String,
    /// Whether the packages are kept installed or uninstalled. Reported false
    /// once none of an absent instance's packages are installed.
    #[serde(
        rename = "_exist",
        default = "dotfiles_dsc_resource::default_true",
        skip_serializing_if = "dotfiles_dsc_resource::is_true"
    )]
    exist: bool,
    /// Reported, never asked for: the packages not installed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    missing: Option<Vec<String>>,
    /// Reported, never asked for: the absent packages installed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    present: Option<Vec<String>>,
    #[serde(
        rename = "_inDesiredState",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    in_desired_state: Option<bool>,
}

fn winget_source() -> String {
    WINGET.to_owned()
}

/// Runs winget with `args`, keeping its output off this process's stdout,
/// which dsc reads as the result. winget is run by bare name: it's an app
/// execution alias, which the OS resolves where a file lookup may not.
fn winget(args: &[&str]) -> Result<Output, String> {
    Command::new("winget")
        .args(args)
        .output()
        .map_err(|error| format!("couldn't run winget: {error}"))
}

/// The packages `winget export` lists, or `None` where it fails or writes
/// what this resource can't read, which leaves each package to `winget list`.
fn export() -> Option<BTreeSet<String>> {
    let file = std::env::temp_dir().join(format!("dsc-winget-package-{}.json", std::process::id()));
    let path = file.to_string_lossy();
    let ran = winget(&[
        "export",
        "--output",
        &path,
        "--source",
        WINGET,
        "--accept-source-agreements",
        "--disable-interactivity",
    ]);
    let read = std::fs::read_to_string(&file);
    let _ = std::fs::remove_file(&file);
    ran.ok()
        .filter(|output| output.status.success())
        .and(read.ok())
        .and_then(|json| exported(&json).ok())
}

/// Whether winget lists `id` from `source` installed.
fn list(id: &str, source: &str) -> Result<bool, String> {
    let output = winget(&[
        "list",
        "--id",
        id,
        "--exact",
        "--source",
        source,
        "--accept-source-agreements",
        "--disable-interactivity",
    ])?;
    listed(
        output.status.code(),
        &String::from_utf8_lossy(&output.stdout),
    )
}

/// Runs winget with `args`, failing with what it printed when it fails.
fn run(args: &[String]) -> Result<(), String> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let output = winget(&args)?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!(
            "winget {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stdout).trim()
        ))
    }
}

/// Installs `packages` from `source` through one `winget import`, from a
/// file naming the source as `winget source export` reports it, which the
/// import file's schema requires in full.
fn import(source: &str, packages: &[Package]) -> Result<(), String> {
    let sources = winget(&["source", "export"])?;
    let details = source_details(&String::from_utf8_lossy(&sources.stdout), source)?;
    let file = std::env::temp_dir().join(format!(
        "dsc-winget-package-import-{}.json",
        std::process::id()
    ));
    std::fs::write(&file, import_document(&details, packages))
        .map_err(|error| format!("couldn't write {}: {error}", file.display()))?;
    let imported = run(&import_args(&file.to_string_lossy()));
    let _ = std::fs::remove_file(&file);
    imported
}

impl Instance {
    /// The packages of this instance winget doesn't hold as asked. Only the
    /// winget source has an export to read; another source asks per package.
    fn observe(&self) -> Result<Unsettled, String> {
        let exported = (self.source == WINGET).then(export).flatten();
        unsettled(&self.packages, self.exist, |id| {
            installed(id, exported.as_ref(), |id| list(id, &self.source))
        })
    }

    /// This instance as winget holds it now, given what `observe` found.
    fn report(&self, unsettled: &Unsettled, in_desired_state: Option<bool>) -> Instance {
        let (missing, present) = match unsettled {
            Unsettled::Missing(_) => (Some(ids(unsettled)), None),
            Unsettled::Present(_) => (None, Some(ids(unsettled))),
        };
        Instance {
            packages: self.packages.clone(),
            source: self.source.clone(),
            exist: unsettled.exist(),
            missing,
            present,
            in_desired_state,
        }
    }
}

/// The resource: a list of winget packages kept installed or absent, as
/// `Instance` describes.
struct WinGetPackage;

impl Resource for WinGetPackage {
    type Instance = Instance;

    fn get(&self, instance: &Instance) -> Result<Instance, String> {
        Ok(instance.report(&instance.observe()?, None))
    }

    fn test(&self, instance: &Instance) -> Result<Instance, String> {
        let unsettled = instance.observe()?;
        Ok(instance.report(&unsettled, Some(unsettled.is_settled())))
    }

    /* dsc skips `test` for a resource that implements its own pretest, so
     * this runs on every apply: a list already held starts no install. */
    fn set(&self, instance: &Instance) -> Result<Instance, String> {
        let before = instance.observe()?;
        if before.is_settled() {
            return Ok(instance.report(&before, None));
        }
        if let Unsettled::Missing(missing) = &before {
            import(&instance.source, missing)?;
        }
        for args in uninstalls(&before, &instance.source) {
            run(&args)?;
        }
        let after = instance.observe()?;
        if let Some(leftover) = after.leftover("winget", Package::id) {
            return Err(leftover);
        }
        Ok(instance.report(&after, None))
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run("dsc-winget-package", &WinGetPackage)
}
