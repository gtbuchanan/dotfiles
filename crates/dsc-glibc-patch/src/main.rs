//! `dsc-glibc-patch`: the `Dotfiles.Termux/GlibcPatch` DSC resource, which
//! keeps a glibc binary's ELF interpreter pointed at glibc-runner's loader,
//! the way `grun -c` patches it, so it runs on Termux without `grun`. dsc runs
//! it per instance as `get`, `test` or `set`, passing the instance as JSON;
//! see dsc-glibc-patch.dsc.resource.json beside this crate's manifest.

use dotfiles_dsc_glibc_patch::effects::Effects;
use dotfiles_dsc_glibc_patch::resource::GlibcPatch;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

/// The resource's effects as the binary has them: the Termux environment,
/// the machine it was built for, and grun as PATH finds it.
struct Live;

impl Effects for Live {
    fn prefix(&self) -> Result<PathBuf, String> {
        std::env::var_os("TERMUX__PREFIX")
            .or_else(|| std::env::var_os("PREFIX"))
            .map(PathBuf::from)
            .ok_or_else(|| "neither TERMUX__PREFIX nor PREFIX is set".to_owned())
    }

    fn arch(&self) -> &str {
        std::env::consts::ARCH
    }

    fn grun(&self, path: &Path) -> Result<(), String> {
        let output = Command::new("grun")
            .arg("-c")
            .arg(path)
            .output()
            .map_err(|error| format!("couldn't run grun: {error}"))?;
        if output.status.success() {
            Ok(())
        } else {
            Err(format!(
                "grun -c failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ))
        }
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run("dsc-glibc-patch", &GlibcPatch::new(Live), String::clone)
}
