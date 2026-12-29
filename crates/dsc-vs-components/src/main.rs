//! `dsc-vs-components`: the `Dotfiles.Windows/VSComponents` DSC resource,
//! which keeps a list of components installed in one Visual Studio
//! installation, or uninstalled. dsc runs it per instance as `get`, `test` or
//! `set`, passing the instance as JSON. `dsc-vs-components manifest` prints
//! the resource manifest dsc discovers it by.

use dotfiles_dsc_resource::Log;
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
    dotfiles_dsc_resource::run_with_manifest(
        NAME,
        env!("CARGO_PKG_VERSION"),
        &VSComponents::new(Live),
        dotfiles_dsc_resource::render_chain,
    )
}
