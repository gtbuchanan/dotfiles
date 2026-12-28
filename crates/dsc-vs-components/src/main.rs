//! `dsc-vs-components`: the `Dotfiles.Windows/VSComponents` DSC resource,
//! which keeps a list of components installed in one Visual Studio
//! installation, or uninstalled. dsc runs it per instance as `get`, `test`
//! or `set`, passing the instance as JSON; see
//! dsc-vs-components.dsc.resource.json beside this crate's manifest.

use dotfiles_dsc_resource::Log;
use dotfiles_dsc_vs_components::Unsettled;
use dotfiles_dsc_vs_components::effects::{Effects, Ran};
use dotfiles_dsc_vs_components::error::Error;
use dotfiles_dsc_vs_components::event::Event;
use dotfiles_dsc_vs_components::resource::VSComponents;
use std::path::PathBuf;
use std::process::{Command, ExitCode, Output};

/// The installer's directory, which holds both `vswhere.exe` and
/// `setup.exe` wherever Visual Studio is installed.
fn installer_dir() -> Result<PathBuf, Error> {
    let program_files = std::env::var_os("ProgramFiles(x86)").ok_or(Error::ProgramFilesX86Unset)?;
    Ok(PathBuf::from(program_files)
        .join("Microsoft Visual Studio")
        .join("Installer"))
}

/// Runs `program` from the installer's directory with `args`, keeping its
/// output off this process's stdout, which dsc reads as the result. The
/// name takes the platform's executable suffix, so the tests' stubs serve
/// off Windows too.
fn run(program: &'static str, args: &[String]) -> Result<Output, Error> {
    let executable = format!("{program}{}", std::env::consts::EXE_SUFFIX);
    Command::new(installer_dir()?.join(executable))
        .args(args)
        .output()
        .map_err(|source| Error::ToolUnrunnable {
            tool: program,
            source,
        })
}

/// The name dsc knows the resource by, which its messages carry.
const NAME: &str = "dsc-vs-components";

const LOG: Log = Log::new(NAME);

/// `event` as the line dsc shows.
fn render(event: &Event) -> String {
    match event {
        Event::Installing { components } => format!("installing {}", components.join(" ")),
        Event::Uninstalling { components } => format!("uninstalling {}", components.join(" ")),
        Event::RebootRequired => "the Visual Studio installer changed the components; the change takes effect after a restart".to_owned(),
    }
}

/// `error` as the line dsc shows.
fn render_error(error: &Error) -> String {
    match error {
        Error::ProgramFilesX86Unset => "ProgramFiles(x86) isn't set".to_owned(),
        Error::ToolUnrunnable { tool, source } => format!("couldn't run {tool}: {source}"),
        Error::VswhereFailed { printed } => format!("vswhere failed: {printed}"),
        Error::VswhereOutputUnreadable { source } => {
            format!("couldn't read vswhere's output: {source}")
        }
        Error::Ambiguous { product, channel } => {
            format!("more than one installation of {product} from {channel}")
        }
        Error::Incomplete { path } => format!(
            "the installation at {path} is incomplete; repair it in the Visual Studio Installer"
        ),
        Error::NotInstalled { product, channel } => {
            format!("{product} isn't installed from {channel}")
        }
        Error::InstallerFailed { code, printed } => {
            installer_failure(&format!("failed with exit code {code}"), printed)
        }
        Error::InstallerKilled { printed } => installer_failure("was ended by a signal", printed),
        Error::Unsettled(unsettled) => {
            let state = match unsettled {
                Unsettled::Missing(_) => "uninstalled",
                Unsettled::Present(_) => "installed",
            };
            format!(
                "the Visual Studio installer left {} {state}",
                unsettled.items().join(" ")
            )
        }
    }
}

/// The line for an installer run that `ended` as it did, carrying what it
/// `printed`. Its own detail goes to log files rather than to the console
/// under `--quiet`, so the line names where they are.
fn installer_failure(ended: &str, printed: &str) -> String {
    let printed = if printed.is_empty() {
        String::new()
    } else {
        format!(": {printed}")
    };
    format!(
        "the Visual Studio installer {ended}{printed} (its logs are the dd_*.log files in %TEMP%)"
    )
}

/// The resource's effects as the binary has them: the installer's own
/// programs, and trace lines on stderr where dsc reads them.
struct Live;

impl Effects for Live {
    fn vswhere(&self) -> Result<String, Error> {
        let args = [
            "-all",
            "-prerelease",
            "-products",
            "*",
            "-include",
            "packages",
            "-format",
            "json",
            "-utf8",
        ]
        .map(str::to_owned);
        let output = run("vswhere", &args)?;
        if output.status.success() {
            Ok(String::from_utf8_lossy(&output.stdout).into_owned())
        } else {
            Err(Error::VswhereFailed {
                printed: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
            })
        }
    }

    fn setup(&self, args: &[String]) -> Result<Ran, Error> {
        let output = run("setup", args)?;
        Ok((
            output.status.code(),
            String::from_utf8_lossy(&output.stdout).into_owned(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
        ))
    }

    fn report(&self, event: Event) {
        let line = render(&event);
        match event {
            Event::Installing { .. } | Event::Uninstalling { .. } => LOG.info(&line),
            Event::RebootRequired => LOG.warn(&line),
        }
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run(NAME, &VSComponents::new(Live), render_error)
}

#[cfg(test)]
mod tests {
    use super::render_error;
    use dotfiles_dsc_vs_components::error::Error;

    #[test]
    fn words_an_installer_tool_that_could_not_run() {
        assert_eq!(
            render_error(&Error::ToolUnrunnable {
                tool: "setup",
                source: std::io::Error::other("not found")
            }),
            "couldn't run setup: not found"
        );
    }

    #[test]
    fn words_an_installer_failure_with_what_it_printed() {
        assert_eq!(
            render_error(&Error::InstallerFailed {
                code: 8006,
                printed: "Visual Studio is running".to_owned()
            }),
            "the Visual Studio installer failed with exit code 8006: Visual Studio is running (its logs are the dd_*.log files in %TEMP%)"
        );
    }

    #[test]
    fn points_at_the_logs_when_the_installer_printed_nothing() {
        assert_eq!(
            render_error(&Error::InstallerFailed {
                code: 1,
                printed: String::new()
            }),
            "the Visual Studio installer failed with exit code 1 (its logs are the dd_*.log files in %TEMP%)"
        );
    }

    #[test]
    fn words_an_installer_a_signal_ended() {
        assert_eq!(
            render_error(&Error::InstallerKilled {
                printed: String::new()
            }),
            "the Visual Studio installer was ended by a signal (its logs are the dd_*.log files in %TEMP%)"
        );
    }

    #[test]
    fn words_an_incomplete_installation() {
        assert_eq!(
            render_error(&Error::Incomplete {
                path: "C:\\VS\\p".to_owned()
            }),
            "the installation at C:\\VS\\p is incomplete; repair it in the Visual Studio Installer"
        );
    }
}
