//! `dsc-path-entry`: the `Dotfiles.Windows/PathEntry` DSC resource, which owns
//! one entry of a user or machine PATH-like variable. dsc runs it per instance
//! as `get`, `test` or `set`, passing the instance as JSON; see
//! dsc-path-entry.dsc.resource.json beside this crate's manifest.

use dotfiles_dsc_path_entry::effects::Effects;
use dotfiles_dsc_path_entry::resource::PathEntry;
use dotfiles_win_env::{self as variable, Error, Scope};
use std::process::ExitCode;

/// The resource's effects as the binary has them: the registry.
struct Live;

impl Effects for Live {
    fn read(&self, scope: Scope, name: &str) -> Result<Vec<String>, Error> {
        variable::read(scope, name)
    }

    fn write(&self, scope: Scope, name: &str, entries: &[String]) -> Result<(), Error> {
        variable::write(scope, name, entries)
    }

    fn expand(&self, entry: &str) -> String {
        variable::expand(entry)
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run("dsc-path-entry", &PathEntry::new(Live), ToString::to_string)
}
