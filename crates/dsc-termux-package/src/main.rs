//! `dsc-termux-package`: the `Dotfiles.Termux/Package` DSC resource, which
//! keeps a list of Termux packages installed. dsc runs it per instance as
//! `get`, `test` or `set`, passing the instance as JSON; see
//! dsc-termux-package.dsc.resource.json beside this crate's manifest.

use dotfiles_dsc_termux_package::QUERY_FORMAT;
use dotfiles_dsc_termux_package::effects::Effects;
use dotfiles_dsc_termux_package::resource::Package;
use std::process::{Command, ExitCode, Output};

/// Runs `command`, keeping its output off this process's stdout, which dsc
/// reads as the result.
fn run(command: &mut Command, what: &str) -> Result<Output, String> {
    command
        .output()
        .map_err(|error| format!("couldn't run {what}: {error}"))
}

/// The resource's effects as the binary has them: dpkg and pkg as PATH finds
/// them.
struct Live;

impl Effects for Live {
    fn query(&self, packages: &[String]) -> Result<String, String> {
        let output = run(
            Command::new("dpkg-query")
                .arg("-W")
                .arg(format!("-f={QUERY_FORMAT}"))
                .args(packages),
            "dpkg-query",
        )?;
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }

    fn pkg(&self, args: &[String]) -> Result<(), String> {
        let output = run(Command::new("pkg").args(args), "pkg")?;
        if output.status.success() {
            Ok(())
        } else {
            Err(format!(
                "pkg {} failed: {}",
                args.join(" "),
                String::from_utf8_lossy(&output.stderr).trim()
            ))
        }
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run("dsc-termux-package", &Package::new(Live))
}
