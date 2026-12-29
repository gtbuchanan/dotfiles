//! `dsc-termux-package`: the `Dotfiles.Termux/Package` DSC resource, which
//! keeps a list of Termux packages installed. dsc runs it per instance as
//! `get`, `test` or `set`, passing the instance as JSON. `dsc-termux-package
//! manifest` prints the resource manifest dsc discovers it by.

use dotfiles_dsc_resource::Log;
use dotfiles_dsc_termux_package::QUERY_FORMAT;
use dotfiles_dsc_termux_package::effects::Effects;
use dotfiles_dsc_termux_package::error::Error;
use dotfiles_dsc_termux_package::event::Event;
use dotfiles_dsc_termux_package::resource::Package;
use std::process::{Command, ExitCode, Output};

/// Runs `command`, keeping its output off this process's stdout, which dsc
/// reads as the result.
fn run(command: &mut Command, tool: &'static str) -> Result<Output, Error> {
    command
        .output()
        .map_err(|source| Error::ToolUnrunnable { tool, source })
}

/// The name dsc knows the resource by, which its messages carry.
const NAME: &str = "dsc-termux-package";

const LOG: Log = Log::new(NAME);

/// `event` as the line dsc shows.
fn render(event: &Event) -> String {
    match event {
        Event::Installing { packages } => format!("installing {}", packages.join(" ")),
    }
}

/// The resource's effects as the binary has them: dpkg and pkg as PATH finds
/// them, and progress on stderr where dsc reads it.
struct Live;

impl Effects for Live {
    fn query(&self, packages: &[String]) -> Result<String, Error> {
        let output = run(
            Command::new("dpkg-query")
                .arg("-W")
                .arg(format!("-f={QUERY_FORMAT}"))
                .args(packages),
            "dpkg-query",
        )?;
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }

    fn pkg(&self, args: &[String]) -> Result<(), Error> {
        let output = run(Command::new("pkg").args(args), "pkg")?;
        if output.status.success() {
            Ok(())
        } else {
            Err(Error::PkgFailed {
                args: args.to_vec(),
                printed: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
            })
        }
    }

    fn report(&self, event: Event) {
        LOG.info(&render(&event));
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run_with_manifest(
        NAME,
        env!("CARGO_PKG_VERSION"),
        &Package::new(Live),
        dotfiles_dsc_resource::render_chain,
    )
}
