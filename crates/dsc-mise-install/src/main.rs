//! `dsc-mise-install`: the `Dotfiles/MiseInstall` DSC resource, which keeps
//! every tool the global mise config pins installed. dsc runs it per instance
//! as `get`, `test` or `set`, passing the instance as JSON; see
//! dsc-mise-install.dsc.resource.json beside this crate's manifest.

use dotfiles_dsc_mise_install::effects::Effects;
use dotfiles_dsc_mise_install::resource::MiseInstall;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Output};

/// Runs mise from `home` with `args`, keeping its output off this process's
/// stdout, which dsc reads as the result. From home, only the global config
/// is in scope, as a project's would pull its whole toolchain.
fn mise(home: &Path, args: &[&str]) -> Result<Output, String> {
    Command::new("mise")
        .arg("-C")
        .arg(home)
        .args(args)
        .output()
        .map_err(|error| format!("couldn't run mise: {error}"))
}

/// `output`'s stderr, trimmed, for an error message.
fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).trim().to_owned()
}

/// The resource's effects as the binary has them: mise as PATH finds it, run
/// from `home`.
struct Live {
    home: PathBuf,
}

impl Effects for Live {
    fn list(&self) -> Result<String, String> {
        let listing = mise(&self.home, &["ls", "--missing", "--json"])?;
        if listing.status.success() {
            Ok(String::from_utf8_lossy(&listing.stdout).into_owned())
        } else {
            Err(format!("mise ls failed: {}", stderr(&listing)))
        }
    }

    fn install(&self) -> Result<(), String> {
        let install = mise(&self.home, &["install"])?;
        if install.status.success() {
            Ok(())
        } else {
            Err(format!("mise install failed: {}", stderr(&install)))
        }
    }
}

fn main() -> ExitCode {
    let Some(home) = std::env::home_dir() else {
        eprintln!("dsc-mise-install: can't find the home directory");
        return ExitCode::FAILURE;
    };
    dotfiles_dsc_resource::run("dsc-mise-install", &MiseInstall::new(Live { home }))
}
