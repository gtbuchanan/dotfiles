//! `dsc-shortcut`: the `Dotfiles.Windows/Shortcut` DSC resource, which owns
//! one shell link (`.lnk`) file. dsc runs it per instance as `get`, `test` or
//! `set`, passing the instance as JSON; see dsc-shortcut.dsc.resource.json
//! beside this crate's manifest.

use dotfiles_dsc_shortcut::effects::Effects;
use dotfiles_dsc_shortcut::link;
use dotfiles_dsc_shortcut::resource::Shortcut;
use std::fs;
use std::path::Path;
use std::process::ExitCode;

/// The resource's effects as the binary has them: the shell's links, and
/// the file system around them.
struct Live;

impl Effects for Live {
    fn target(&self, path: &Path) -> Result<Option<String>, String> {
        link::target(path)
    }

    fn write(&self, path: &Path, target: &str) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("couldn't create {}: {error}", parent.display()))?;
        }
        link::write(path, target)
    }

    fn remove(&self, path: &Path) -> Result<(), String> {
        fs::remove_file(path)
            .map_err(|error| format!("couldn't remove {}: {error}", path.display()))
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run("dsc-shortcut", &Shortcut::new(Live), String::clone)
}
