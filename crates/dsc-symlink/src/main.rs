//! `dsc-symlink`: the `Dotfiles/Symlink` DSC resource, which owns one
//! symbolic link. dsc runs it per instance as `get`, `test` or `set`, passing
//! the instance as JSON; see dsc-symlink.dsc.resource.json beside this
//! crate's manifest.

use dotfiles_dsc_symlink::effects::Effects;
use dotfiles_dsc_symlink::resource::Symlink;
use dotfiles_dsc_symlink::{Found, link};
use std::path::Path;
use std::process::ExitCode;

/// The resource's effects as the binary has them: links on disk.
struct Live;

impl Effects for Live {
    fn find(&self, path: &Path) -> Result<Found, String> {
        link::find(path)
    }

    fn create(&self, path: &Path, target: &Path) -> Result<(), String> {
        link::create(path, target)
    }

    fn remove(&self, path: &Path) -> Result<(), String> {
        link::remove(path)
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run("dsc-symlink", &Symlink::new(Live), String::clone)
}
