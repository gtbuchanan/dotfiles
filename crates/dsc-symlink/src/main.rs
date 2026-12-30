//! `dsc-symlink`: the `Dotfiles/Symlink` DSC resource, which owns one
//! symbolic link. dsc runs it per instance as `get`, `test` or `set`, passing
//! the instance as JSON. `dsc-symlink manifest` prints the resource manifest
//! dsc discovers it by.

use dotfiles_dsc_symlink::Error;
use dotfiles_dsc_symlink::effects::Effects;
use dotfiles_dsc_symlink::resource::Symlink;
use dotfiles_symlink::Found;
use std::path::Path;
use std::process::ExitCode;

/// The resource's effects as the binary has them: links on disk.
struct Live;

impl Effects for Live {
    fn find(&self, path: &Path) -> Result<Found, Error> {
        dotfiles_symlink::find(path)
    }

    fn create(&self, path: &Path, target: &Path) -> Result<(), Error> {
        dotfiles_symlink::create(path, target)
    }

    fn remove(&self, path: &Path) -> Result<(), Error> {
        dotfiles_symlink::remove(path)
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run!(dotfiles_dsc_resource::render_chain; &Symlink::new(Live))
}
