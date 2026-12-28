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
        Error::WingetUnrunnable { source } => format!("couldn't run winget: {source}"),
        Error::WingetFailed { args, printed } => {
            format!("winget {} failed: {printed}", args.join(" "))
        }
        Error::ImportUnwritable { path, source } => {
            format!("couldn't write {}: {source}", path.display())
        }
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
fn winget(args: &[&str]) -> Result<Output, Error> {
    Command::new("winget")
        .args(args)
        .output()
        .map_err(|source| Error::WingetUnrunnable { source })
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

    fn list(&self, id: &str, source: &str) -> Result<(Option<i32>, String), Error> {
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

    fn sources(&self) -> Result<String, Error> {
        let sources = winget(&["source", "export"])?;
        Ok(String::from_utf8_lossy(&sources.stdout).into_owned())
    }

    fn import(&self, document: &str) -> Result<(), Error> {
        let file = std::env::temp_dir().join(format!(
            "dsc-winget-package-import-{}.json",
            std::process::id()
        ));
        if let Err(source) = std::fs::write(&file, document) {
            return Err(Error::ImportUnwritable { path: file, source });
        }
        let imported = self.run(&import_args(&file.to_string_lossy()));
        let _ = std::fs::remove_file(&file);
        imported
    }

    fn run(&self, args: &[String]) -> Result<(), Error> {
        let words: Vec<&str> = args.iter().map(String::as_str).collect();
        let output = winget(&words)?;
        if output.status.success() {
            Ok(())
        } else {
            Err(Error::WingetFailed {
                args: args.to_vec(),
                printed: String::from_utf8_lossy(&output.stdout).trim().to_owned(),
            })
        }
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run(NAME, &WinGetPackage::new(Live), render_error)
}

#[cfg(test)]
mod tests {
    use super::render_error;
    use dotfiles_dsc_winget_package::error::Error;

    #[test]
    fn words_an_import_document_it_could_not_write() {
        let error = Error::ImportUnwritable {
            path: "/tmp/import.json".into(),
            source: std::io::Error::other("disk full"),
        };
        assert_eq!(
            render_error(&error),
            "couldn't write /tmp/import.json: disk full"
        );
    }
}
