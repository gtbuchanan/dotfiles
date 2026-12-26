//! `dsc-vscode-extension`: the `Dotfiles/VSCodeExtension` DSC resource, which
//! keeps a list of VS Code extensions installed, or absent. dsc runs it per
//! instance as `get`, `test` or `set`, passing the instance as JSON; see
//! dsc-vscode-extension.dsc.resource.json beside this crate's manifest.

use dotfiles_dsc_resource::Resource;
use dotfiles_dsc_vscode_extension::{Unsettled, failure, installed, settle_args, unsettled};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Output};

/// One instance of the resource, as dsc passes it and as it's reported back.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Instance {
    /// The extension IDs, each `publisher.name`.
    extensions: Vec<String>,
    /// Whether the extensions are kept installed or uninstalled. Reported
    /// false once none of an absent instance's extensions are installed.
    #[serde(
        rename = "_exist",
        default = "dotfiles_dsc_resource::default_true",
        skip_serializing_if = "dotfiles_dsc_resource::is_true"
    )]
    exist: bool,
    /// Reported, never asked for: the extensions not installed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    missing: Option<Vec<String>>,
    /// Reported, never asked for: the absent extensions installed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    present: Option<Vec<String>>,
    #[serde(
        rename = "_inDesiredState",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    in_desired_state: Option<bool>,
}

/// `code` as PATH resolves it, so the `code.cmd` VS Code puts there serves
/// on Windows, or `None` where VS Code isn't on PATH. The registry's PATH
/// counts on Windows, which is where a VS Code installed earlier in the
/// same dsc run puts it.
fn find_code() -> Option<PathBuf> {
    dotfiles_find_program::find("code")
}

/// Runs `code` at `program` with `args`, keeping its output off this
/// process's stdout, which dsc reads as the result.
fn run(program: &Path, args: &[String]) -> Result<Output, String> {
    let output = Command::new(program)
        .args(args)
        .output()
        .map_err(|error| format!("couldn't run code: {error}"))?;
    if output.status.success() {
        Ok(output)
    } else {
        Err(failure(
            args,
            &String::from_utf8_lossy(&output.stdout),
            &String::from_utf8_lossy(&output.stderr),
        ))
    }
}

impl Instance {
    /// The extensions of this instance VS Code doesn't hold as asked.
    fn observe(&self) -> Result<Unsettled, String> {
        let listed = match find_code() {
            Some(code) => Some(installed(&String::from_utf8_lossy(
                &run(&code, &["--list-extensions".to_owned()])?.stdout,
            ))),
            None => None,
        };
        unsettled(&self.extensions, self.exist, listed.as_ref())
    }

    /// This instance as VS Code holds it now, given what `observe` found.
    fn report(&self, unsettled: &Unsettled, in_desired_state: Option<bool>) -> Instance {
        let (missing, present) = match unsettled {
            Unsettled::Missing(ids) => (Some(ids.clone()), None),
            Unsettled::Present(ids) => (None, Some(ids.clone())),
        };
        Instance {
            extensions: self.extensions.clone(),
            exist: unsettled.exist(),
            missing,
            present,
            in_desired_state,
        }
    }
}

/// The resource: a list of VS Code extensions kept installed or absent, as
/// `Instance` describes.
struct VSCodeExtension;

impl Resource for VSCodeExtension {
    type Instance = Instance;

    fn get(&self, instance: &Instance) -> Result<Instance, String> {
        Ok(instance.report(&instance.observe()?, None))
    }

    fn test(&self, instance: &Instance) -> Result<Instance, String> {
        let unsettled = instance.observe()?;
        Ok(instance.report(&unsettled, Some(unsettled.is_settled())))
    }

    fn set(&self, instance: &Instance) -> Result<Instance, String> {
        let before = instance.observe()?;
        if before.is_settled() {
            return Ok(instance.report(&before, None));
        }
        /* Unsettled extensions mean `observe` found code on PATH. */
        let code = find_code().ok_or("couldn't find code on PATH")?;
        run(&code, &settle_args(&before))?;
        let after = instance.observe()?;
        if let Some(leftover) = after.leftover("code", String::as_str) {
            return Err(leftover);
        }
        Ok(instance.report(&after, None))
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run("dsc-vscode-extension", &VSCodeExtension)
}
