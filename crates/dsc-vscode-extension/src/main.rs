//! `dsc-vscode-extension`: the `Dotfiles/VSCodeExtension` DSC resource, which
//! keeps a list of VS Code extensions installed, or absent. dsc runs it per
//! instance as `get`, `test` or `set`, passing the instance as JSON; see
//! dsc-vscode-extension.dsc.resource.json beside this crate's manifest.

use dotfiles_dsc_resource::Log;
use dotfiles_dsc_vscode_extension::effects::Effects;
use dotfiles_dsc_vscode_extension::event::Event;
use dotfiles_dsc_vscode_extension::failure;
use dotfiles_dsc_vscode_extension::resource::VSCodeExtension;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Output};

/// The name dsc knows the resource by, which its messages carry.
const NAME: &str = "dsc-vscode-extension";

const LOG: Log = Log::new(NAME);

/// `event` as the line dsc shows.
fn render(event: &Event) -> String {
    match event {
        Event::Installing { extensions } => format!("installing {}", extensions.join(" ")),
        Event::Uninstalling { extensions } => format!("uninstalling {}", extensions.join(" ")),
    }
}

/// `code` as PATH resolves it, so the `code.cmd` VS Code puts there serves
/// on Windows, or `None` where VS Code isn't on PATH. The registry's PATH
/// counts on Windows, which is where a VS Code installed earlier in the
/// same dsc run puts it.
fn find_code() -> Option<PathBuf> {
    dotfiles_find_program::find("code")
}

/// Runs `code` at `program` with `args`, keeping its output off this
/// process's stdout, which dsc reads as the result.
fn run(program: &Path, args: &[String]) -> Result<Output, String> {
    let output = Command::new(program)
        .args(args)
        .output()
        .map_err(|error| format!("couldn't run code: {error}"))?;
    if output.status.success() {
        Ok(output)
    } else {
        Err(failure(
            args,
            &String::from_utf8_lossy(&output.stdout),
            &String::from_utf8_lossy(&output.stderr),
        ))
    }
}

/// The resource's effects as the binary has them: `code` as PATH finds it.
struct Live;

impl Effects for Live {
    fn report(&self, event: Event) {
        LOG.info(&render(&event));
    }

    fn list(&self) -> Result<Option<String>, String> {
        find_code()
            .map(|code| {
                let output = run(&code, &["--list-extensions".to_owned()])?;
                Ok(String::from_utf8_lossy(&output.stdout).into_owned())
            })
            .transpose()
    }

    fn code(&self, args: &[String]) -> Result<(), String> {
        let code = find_code().ok_or("couldn't find code on PATH")?;
        run(&code, args).map(|_| ())
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run(NAME, &VSCodeExtension::new(Live), String::clone)
}
