//! `dsc-glibc-patch`: the `Dotfiles.Termux/GlibcPatch` DSC resource, which
//! keeps a glibc binary's ELF interpreter pointed at glibc-runner's loader,
//! the way `grun -c` patches it, so it runs on Termux without `grun`. dsc runs
//! it per instance as `get`, `test` or `set`, passing the instance as JSON;
//! see dsc-glibc-patch.dsc.resource.json beside this crate's manifest.

use dotfiles_dsc_glibc_patch::{Interpreter, interpreter, loader};
use dotfiles_dsc_resource::Resource;
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

/// One instance of the resource, as dsc passes it and as it's reported back.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Instance {
    path: PathBuf,
    /// Reported, never asked for: the interpreter the binary names now, so a
    /// set that patches it shows as a change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    interpreter: Option<String>,
    #[serde(
        rename = "_inDesiredState",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    in_desired_state: Option<bool>,
}

/// The Termux prefix this process runs under.
fn prefix() -> Result<PathBuf, String> {
    std::env::var_os("TERMUX__PREFIX")
        .or_else(|| std::env::var_os("PREFIX"))
        .map(PathBuf::from)
        .ok_or_else(|| "neither TERMUX__PREFIX nor PREFIX is set".to_owned())
}

/// The interpreter the binary at `path` names. A static binary is an error:
/// it has none to patch, so an instance naming one is a mistake.
fn current(path: &Path) -> Result<String, String> {
    let mut file =
        File::open(path).map_err(|error| format!("couldn't open {}: {error}", path.display()))?;
    match interpreter(&mut file).map_err(|error| format!("{}: {error}", path.display()))? {
        Interpreter::Dynamic(interpreter) => Ok(interpreter),
        Interpreter::Static => Err(format!(
            "{} is statically linked, with no interpreter to patch",
            path.display()
        )),
    }
}

impl Instance {
    /// This instance as the binary stands now, marked with whether its
    /// interpreter is glibc-runner's loader.
    fn actual(&self) -> Result<Instance, String> {
        let wanted = loader(&prefix()?, std::env::consts::ARCH)?;
        let interpreter = current(&self.path)?;
        Ok(Instance {
            path: self.path.clone(),
            in_desired_state: Some(Path::new(&interpreter) == wanted),
            interpreter: Some(interpreter),
        })
    }
}

/// The resource: one binary patched for glibc-runner, as `Instance`
/// describes.
struct GlibcPatch;

impl Resource for GlibcPatch {
    type Instance = Instance;

    fn get(&self, instance: &Instance) -> Result<Instance, String> {
        let mut state = instance.actual()?;
        state.in_desired_state = None;
        Ok(state)
    }

    fn test(&self, instance: &Instance) -> Result<Instance, String> {
        instance.actual()
    }

    fn set(&self, instance: &Instance) -> Result<Instance, String> {
        if instance.actual()?.in_desired_state != Some(true) {
            let output = Command::new("grun")
                .arg("-c")
                .arg(&instance.path)
                .output()
                .map_err(|error| format!("couldn't run grun: {error}"))?;
            if !output.status.success() {
                return Err(format!(
                    "grun -c failed: {}",
                    String::from_utf8_lossy(&output.stderr).trim()
                ));
            }
        }
        let state = instance.actual()?;
        if state.in_desired_state == Some(true) {
            Ok(Instance {
                in_desired_state: None,
                ..state
            })
        } else {
            Err(format!(
                "grun -c left {} naming another interpreter",
                instance.path.display()
            ))
        }
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run("dsc-glibc-patch", &GlibcPatch)
}
