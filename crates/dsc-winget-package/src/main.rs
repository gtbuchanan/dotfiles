//! `dsc-winget-package`: the `Dotfiles/WinGetPackage` DSC resource, which
//! keeps a list of winget packages installed, or absent. dsc runs it per
//! instance as `get`, `test` or `set`, passing the instance as JSON; see
//! dsc-winget-package.dsc.resource.json beside this crate's manifest.

use dotfiles_dsc_resource::Log;
use dotfiles_dsc_winget_package::effects::Effects;
use dotfiles_dsc_winget_package::error::Error;
use dotfiles_dsc_winget_package::event::Event;
use dotfiles_dsc_winget_package::resource::WinGetPackage;
use dotfiles_dsc_winget_package::{Unsettled, WINGET, ids, import_args};
use std::process::{Command, ExitCode, Output};

/// The name dsc knows the resource by, which its messages carry.
const NAME: &str = "dsc-winget-package";

const LOG: Log = Log::new(NAME);

/// `event` as the line dsc shows.
fn render(event: &Event) -> String {
    match event {
        Event::Installing { packages } => format!("installing {}", packages.join(" ")),
        Event::Uninstalling { packages } => format!("uninstalling {}", packages.join(" ")),
    }
}

/// `error` as the line dsc shows.
fn render_error(error: &Error) -> String {
    match error {
        Error::Effect(message) => message.clone(),
        Error::ListFailed { code, printed } => {
            format!("winget list failed with 0x{code:08X}: {printed}")
        }
        Error::ListKilled { printed } => format!("winget list was killed: {printed}"),
        Error::NoSource { name } => format!("winget has no source named {name}"),
        Error::Unsettled(unsettled) => {
            let state = match unsettled {
                Unsettled::Missing(_) => "uninstalled",
                Unsettled::Present(_) => "installed",
            };
            format!("winget left {} {state}", ids(unsettled).join(" "))
        }
    }
}

/// Runs winget with `args`, keeping its output off this process's stdout,
/// which dsc reads as the result. winget is run by bare name: it's an app
/// execution alias, which the OS resolves where a file lookup may not.
fn winget(args: &[&str]) -> Result<Output, String> {
    Command::new("winget")
        .args(args)
        .output()
        .map_err(|error| format!("couldn't run winget: {error}"))
}

/// The resource's effects as the binary has them: winget, and temporary
/// files for the documents it reads and writes.
struct Live;

impl Effects for Live {
    fn report(&self, event: Event) {
        LOG.info(&render(&event));
    }

    fn export(&self) -> Option<String> {
        let file =
            std::env::temp_dir().join(format!("dsc-winget-package-{}.json", std::process::id()));
        let path = file.to_string_lossy();
        let ran = winget(&[
            "export",
            "--output",
            &path,
            "--source",
            WINGET,
            "--accept-source-agreements",
            "--disable-interactivity",
        ]);
        let read = std::fs::read_to_string(&file);
        let _ = std::fs::remove_file(&file);
        ran.ok()
            .filter(|output| output.status.success())
            .and(read.ok())
    }

    fn list(&self, id: &str, source: &str) -> Result<(Option<i32>, String), String> {
        let output = winget(&[
            "list",
            "--id",
            id,
            "--exact",
            "--source",
            source,
            "--accept-source-agreements",
            "--disable-interactivity",
        ])?;
        Ok((
            output.status.code(),
            String::from_utf8_lossy(&output.stdout).into_owned(),
        ))
    }

    fn sources(&self) -> Result<String, String> {
        let sources = winget(&["source", "export"])?;
        Ok(String::from_utf8_lossy(&sources.stdout).into_owned())
    }

    fn import(&self, document: &str) -> Result<(), String> {
        let file = std::env::temp_dir().join(format!(
            "dsc-winget-package-import-{}.json",
            std::process::id()
        ));
        std::fs::write(&file, document)
            .map_err(|error| format!("couldn't write {}: {error}", file.display()))?;
        let imported = self.run(&import_args(&file.to_string_lossy()));
        let _ = std::fs::remove_file(&file);
        imported
    }

    fn run(&self, args: &[String]) -> Result<(), String> {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let output = winget(&args)?;
        if output.status.success() {
            Ok(())
        } else {
            Err(format!(
                "winget {} failed: {}",
                args.join(" "),
                String::from_utf8_lossy(&output.stdout).trim()
            ))
        }
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run(NAME, &WinGetPackage::new(Live), render_error)
}
