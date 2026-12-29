//! `dsc-path-entry`: the `Dotfiles.Windows/PathEntry` DSC resource, which owns
//! one entry of a user or machine PATH-like variable. dsc runs it per instance
//! as `get`, `test` or `set`, passing the instance as JSON.
//! `dsc-path-entry manifest` prints the resource manifest dsc discovers it by.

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
    dotfiles_dsc_resource::run_with_manifest(
        "dsc-path-entry",
        env!("CARGO_PKG_VERSION"),
        &PathEntry::new(Live),
        dotfiles_dsc_resource::render_chain,
    )
}

#[cfg(test)]
mod tests {
    use dotfiles_dsc_resource::render_chain;
    use dotfiles_win_env::Error;
    use std::io;

    /* Windows alone can fail a read this way, so no binary test reaches it. */
    #[test]
    fn renders_an_unreadable_variable_behind_what_windows_said() {
        let error = Error::VariableUnreadable {
            name: "Path".to_owned(),
            source: io::Error::other("access denied"),
        };
        assert_eq!(render_chain(&error), "couldn't read Path: access denied");
    }
}
