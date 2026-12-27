//! `dsc-termux-deb`: the `Dotfiles.Termux/Deb` DSC resource, which keeps one
//! package installed from a local `.deb` at a pinned version. dsc runs it per
//! instance as `get`, `test` or `set`, passing the instance as JSON; see
//! dsc-termux-deb.dsc.resource.json beside this crate's manifest.

use dotfiles_dsc_termux_deb::QUERY_FORMAT;
use dotfiles_dsc_termux_deb::effects::Effects;
use dotfiles_dsc_termux_deb::resource::Deb;
use std::ffi::OsString;
use std::process::{Command, ExitCode, Output};

/// Runs `command`, keeping its output off this process's stdout, which dsc
/// reads as the result.
fn run(command: &mut Command, what: &str) -> Result<Output, String> {
    command
        .output()
        .map_err(|error| format!("couldn't run {what}: {error}"))
}

/// The resource's effects as the binary has them: dpkg and apt as PATH finds
/// them.
struct Live;

impl Effects for Live {
    fn query(&self, package: &str) -> Result<String, String> {
        let output = run(
            Command::new("dpkg-query")
                .arg("-W")
                .arg(format!("-f={QUERY_FORMAT}"))
                .arg(package),
            "dpkg-query",
        )?;
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }

    /* dsc gives apt-get no terminal, so it's told not to ask. */
    fn apt_get(&self, args: &[OsString]) -> Result<(), String> {
        let output = run(
            Command::new("apt-get")
                .args(args)
                .env("DEBIAN_FRONTEND", "noninteractive"),
            "apt-get",
        )?;
        if output.status.success() {
            Ok(())
        } else {
            Err(format!(
                "apt-get {} failed: {}",
                args.iter()
                    .map(|arg| arg.to_string_lossy())
                    .collect::<Vec<_>>()
                    .join(" "),
                String::from_utf8_lossy(&output.stderr).trim()
            ))
        }
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run("dsc-termux-deb", &Deb::new(Live), String::clone)
}
