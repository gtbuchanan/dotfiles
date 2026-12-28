//! `dsc-termux-package`: the `Dotfiles.Termux/Package` DSC resource, which
//! keeps a list of Termux packages installed. dsc runs it per instance as
//! `get`, `test` or `set`, passing the instance as JSON; see
//! dsc-termux-package.dsc.resource.json beside this crate's manifest.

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

/// `error` as the line dsc shows.
fn render_error(error: &Error) -> String {
    match error {
        Error::ToolUnrunnable { tool, source } => format!("couldn't run {tool}: {source}"),
        Error::PkgFailed { args, printed } => format!("pkg {} failed: {printed}", args.join(" ")),
        Error::StillMissing { packages } => {
            format!("pkg install left {} missing", packages.join(" "))
        }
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
    dotfiles_dsc_resource::run(NAME, &Package::new(Live), render_error)
}

#[cfg(test)]
mod tests {
    use super::render_error;
    use dotfiles_dsc_termux_package::error::Error;

    #[test]
    fn words_a_tool_that_could_not_run() {
        assert_eq!(
            render_error(&Error::ToolUnrunnable {
                tool: "dpkg-query",
                source: std::io::Error::other("not found")
            }),
            "couldn't run dpkg-query: not found"
        );
    }

    #[test]
    fn words_the_packages_an_install_left_missing() {
        assert_eq!(
            render_error(&Error::StillMissing {
                packages: vec!["proot".to_owned(), "libicu-glibc".to_owned()]
            }),
            "pkg install left proot libicu-glibc missing"
        );
    }
}
