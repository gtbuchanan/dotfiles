//! `dsc-app-alias`: the `Dotfiles.Windows/AppExecutionAlias` DSC resource,
//! which removes an app execution alias. dsc runs it per instance as `get`,
//! `test` or `set`, passing the instance as JSON; see
//! dsc-app-alias.dsc.resource.json beside this crate's manifest.

use dotfiles_dsc_app_alias::effects::Effects;
use dotfiles_dsc_app_alias::error::Error;
use dotfiles_dsc_app_alias::resource::AppExecutionAlias;
use dotfiles_dsc_app_alias::{Found, alias};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// The resource's effects as the binary has them: `LOCALAPPDATA`, and the
/// file system read without following reparse points.
struct Live;

impl Effects for Live {
    fn local_app_data(&self) -> Option<PathBuf> {
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
    }

    fn find(&self, path: &Path) -> Result<Found, Error> {
        alias::find(path)
    }

    fn remove(&self, path: &Path) -> Result<(), Error> {
        fs::remove_file(path).map_err(|source| Error::Undeletable {
            path: path.to_owned(),
            source,
        })
    }
}

/// `error` worded for dsc, which quotes it to whoever ran the configuration.
fn render_error(error: &Error) -> String {
    match error {
        Error::NoLocalAppData => "LOCALAPPDATA isn't set".to_owned(),
        Error::NotAFileName { name } => format!("{name} isn't an alias's file name"),
        Error::OffWindows { path } => format!(
            "can't read {}: dsc-app-alias manages Windows app execution aliases only",
            path.display()
        ),
        Error::Unreadable { path, source } => {
            format!("couldn't read {}: {source}", path.display())
        }
        Error::Undeletable { path, source } => {
            format!("couldn't remove {}: {source}", path.display())
        }
        Error::AliasUncreatable => {
            "can't create an app execution alias: the app that owns it installs it".to_owned()
        }
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run("dsc-app-alias", &AppExecutionAlias::new(Live), render_error)
}

#[cfg(test)]
mod tests {
    use super::render_error;
    use dotfiles_dsc_app_alias::error::Error;
    use std::io;
    use std::path::PathBuf;

    #[test]
    fn words_an_unreadable_path_with_its_cause() {
        let error = Error::Unreadable {
            path: PathBuf::from("wt.exe"),
            source: io::Error::other("access denied"),
        };
        assert_eq!(render_error(&error), "couldn't read wt.exe: access denied");
    }

    #[test]
    fn words_an_undeletable_alias_with_its_cause() {
        let error = Error::Undeletable {
            path: PathBuf::from("wt.exe"),
            source: io::Error::other("access denied"),
        };
        assert_eq!(
            render_error(&error),
            "couldn't remove wt.exe: access denied"
        );
    }
}
