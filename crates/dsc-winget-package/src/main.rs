//! `dsc-winget-package`: the `Dotfiles/WinGetPackage` DSC resource, which
//! keeps a list of winget packages installed, or absent. dsc runs it per
//! instance as `get`, `test` or `set`, passing the instance as JSON; see
//! dsc-winget-package.dsc.resource.json beside this crate's manifest.

use dotfiles_dsc_winget_package::effects::Effects;
use dotfiles_dsc_winget_package::resource::WinGetPackage;
use dotfiles_dsc_winget_package::{WINGET, import_args};
use std::process::{Command, ExitCode, Output};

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
    dotfiles_dsc_resource::run("dsc-winget-package", &WinGetPackage::new(Live))
}
