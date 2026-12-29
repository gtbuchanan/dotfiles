//! `dsc-glibc-patch`: the `Dotfiles.Termux/GlibcPatch` DSC resource, which
//! keeps a glibc binary's ELF interpreter pointed at glibc-runner's loader,
//! the way `grun -c` patches it, so it runs on Termux without `grun`. dsc runs
//! it per instance as `get`, `test` or `set`, passing the instance as JSON.
//! `dsc-glibc-patch manifest` prints the resource manifest dsc discovers it
//! by.

use dotfiles_dsc_glibc_patch::effects::Effects;
use dotfiles_dsc_glibc_patch::error::Error;
use dotfiles_dsc_glibc_patch::resource::GlibcPatch;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

/// The resource's effects as the binary has them: the Termux environment,
/// the machine it was built for, and grun as PATH finds it.
struct Live;

impl Effects for Live {
    fn prefix(&self) -> Result<PathBuf, Error> {
        std::env::var_os("TERMUX__PREFIX")
            .or_else(|| std::env::var_os("PREFIX"))
            .map(PathBuf::from)
            .ok_or(Error::NoPrefix)
    }

    fn arch(&self) -> &str {
        std::env::consts::ARCH
    }

    fn grun(&self, path: &Path) -> Result<(), Error> {
        let output = Command::new("grun")
            .arg("-c")
            .arg(path)
            .output()
            .map_err(|source| Error::GrunUnrunnable { source })?;
        if output.status.success() {
            Ok(())
        } else {
            Err(Error::GrunFailed {
                printed: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
            })
        }
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run_with_manifest(
        "dsc-glibc-patch",
        env!("CARGO_PKG_VERSION"),
        &GlibcPatch::new(Live),
        dotfiles_dsc_resource::render_chain,
    )
}
