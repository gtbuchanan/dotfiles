//! `dsc-shortcut`: the `Dotfiles.Windows/Shortcut` DSC resource, which owns
//! one shell link (`.lnk`) file. dsc runs it per instance as `get`, `test` or
//! `set`, passing the instance as JSON. `dsc-shortcut manifest` prints the
//! resource manifest dsc discovers it by.

use dotfiles_dsc_shortcut::effects::Effects;
use dotfiles_dsc_shortcut::error::Error;
use dotfiles_dsc_shortcut::link;
use dotfiles_dsc_shortcut::resource::Shortcut;
use std::fs;
use std::path::Path;
use std::process::ExitCode;

/// The resource's effects as the binary has them: the shell's links, and
/// the file system around them.
struct Live;

impl Effects for Live {
    fn target(&self, path: &Path) -> Result<Option<String>, Error> {
        link::target(path)
    }

    fn write(&self, path: &Path, target: &str) -> Result<(), Error> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|source| Error::ParentUncreatable {
                path: parent.to_owned(),
                source,
            })?;
        }
        link::write(path, target)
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
        "dsc-shortcut",
        env!("CARGO_PKG_VERSION"),
        &Shortcut::new(Live),
        dotfiles_dsc_resource::render_chain,
    )
}
