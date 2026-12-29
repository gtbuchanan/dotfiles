//! `dsc-termux-deb`: the `Dotfiles.Termux/Deb` DSC resource, which keeps one
//! package installed from a local `.deb` at a pinned version. dsc runs it per
//! instance as `get`, `test` or `set`, passing the instance as JSON.
//! `dsc-termux-deb manifest` prints the resource manifest dsc discovers it by.

use dotfiles_dsc_termux_deb::QUERY_FORMAT;
use dotfiles_dsc_termux_deb::effects::Effects;
use dotfiles_dsc_termux_deb::error::Error;
use dotfiles_dsc_termux_deb::resource::Deb;
use std::ffi::OsString;
use std::process::{Command, ExitCode, Output};

/// Runs `command`, keeping its output off this process's stdout, which dsc
/// reads as the result.
fn run(command: &mut Command, tool: &'static str) -> Result<Output, Error> {
    command
        .output()
        .map_err(|source| Error::ToolUnrunnable { tool, source })
}

/// The resource's effects as the binary has them: dpkg and apt as PATH finds
/// them.
struct Live;

impl Effects for Live {
    fn query(&self, package: &str) -> Result<String, Error> {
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
    fn apt_get(&self, args: &[OsString]) -> Result<(), Error> {
        let output = run(
            Command::new("apt-get")
                .args(args)
                .env("DEBIAN_FRONTEND", "noninteractive"),
            "apt-get",
        )?;
        if output.status.success() {
            Ok(())
        } else {
            Err(Error::AptGetFailed {
                args: args.to_vec(),
                printed: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
            })
        }
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run_with_manifest(
        "dsc-termux-deb",
        env!("CARGO_PKG_VERSION"),
        &Deb::new(Live),
        dotfiles_dsc_resource::render_chain,
    )
}
