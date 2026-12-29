//! `dsc-app-alias`: the `Dotfiles.Windows/AppExecutionAlias` DSC resource,
//! which removes an app execution alias. dsc runs it per instance as `get`,
//! `test` or `set`, passing the instance as JSON. `dsc-app-alias manifest`
//! prints the resource manifest dsc discovers it by.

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

fn main() -> ExitCode {
    dotfiles_dsc_resource::run_with_manifest(
        "dsc-app-alias",
        env!("CARGO_PKG_VERSION"),
        &AppExecutionAlias::new(Live),
        dotfiles_dsc_resource::render_chain,
    )
}
