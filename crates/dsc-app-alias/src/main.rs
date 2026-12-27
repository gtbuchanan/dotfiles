//! `dsc-app-alias`: the `Dotfiles.Windows/AppExecutionAlias` DSC resource,
//! which removes an app execution alias. dsc runs it per instance as `get`,
//! `test` or `set`, passing the instance as JSON; see
//! dsc-app-alias.dsc.resource.json beside this crate's manifest.

use dotfiles_dsc_app_alias::effects::Effects;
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

    fn find(&self, path: &Path) -> Result<Found, String> {
        alias::find(path)
    }

    fn remove(&self, path: &Path) -> Result<(), String> {
        fs::remove_file(path)
            .map_err(|error| format!("couldn't remove {}: {error}", path.display()))
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run(
        "dsc-app-alias",
        &AppExecutionAlias::new(Live),
        String::clone,
    )
}
