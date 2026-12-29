//! `dsc-symlink`: the `Dotfiles/Symlink` DSC resource, which owns one
//! symbolic link. dsc runs it per instance as `get`, `test` or `set`, passing
//! the instance as JSON. `dsc-symlink manifest` prints the resource manifest
//! dsc discovers it by.

use dotfiles_dsc_symlink::effects::Effects;
use dotfiles_dsc_symlink::error::Error;
use dotfiles_dsc_symlink::resource::Symlink;
use dotfiles_dsc_symlink::{Found, link};
use std::path::Path;
use std::process::ExitCode;

/// The resource's effects as the binary has them: links on disk.
struct Live;

impl Effects for Live {
    fn find(&self, path: &Path) -> Result<Found, Error> {
        link::find(path)
    }

    fn create(&self, path: &Path, target: &Path) -> Result<(), Error> {
        link::create(path, target)
    }

    fn remove(&self, path: &Path) -> Result<(), Error> {
        link::remove(path)
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run_with_manifest(
        "dsc-symlink",
        env!("CARGO_PKG_VERSION"),
        &Symlink::new(Live),
        dotfiles_dsc_resource::render_chain,
    )
}
