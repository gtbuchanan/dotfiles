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
    dotfiles_dsc_resource::run("dsc-path-entry", &PathEntry::new(Live), render_error)
}

/// What `error` reads as on stderr.
fn render_error(error: &Error) -> String {
    const NO_REGISTRY: &str = "only Windows keeps environment variables in a registry";
    match error {
        Error::KeyUnopenable { path, source } => format!("couldn't open {path}: {source}"),
        Error::VariableUnreadable { name, source } => format!("couldn't read {name}: {source}"),
        Error::VariableUnwritable { name, source } => format!("couldn't write {name}: {source}"),
        Error::NoRegistryToRead { name } => format!("can't read {name}: {NO_REGISTRY}"),
        Error::NoRegistryToWrite { name } => format!("can't write {name}: {NO_REGISTRY}"),
    }
}

#[cfg(test)]
mod tests {
    use super::render_error;
    use dotfiles_win_env::Error;
    use std::io;

    #[test]
    fn renders_an_unopenable_key() {
        let error = Error::KeyUnopenable {
            path: "Environment",
            source: io::Error::other("access denied"),
        };
        assert_eq!(
            render_error(&error),
            "couldn't open Environment: access denied"
        );
    }

    #[test]
    fn renders_an_unreadable_variable() {
        let error = Error::VariableUnreadable {
            name: "Path".to_owned(),
            source: io::Error::other("access denied"),
        };
        assert_eq!(render_error(&error), "couldn't read Path: access denied");
    }

    #[test]
    fn renders_an_unwritable_variable() {
        let error = Error::VariableUnwritable {
            name: "Path".to_owned(),
            source: io::Error::other("access denied"),
        };
        assert_eq!(render_error(&error), "couldn't write Path: access denied");
    }

    #[test]
    fn renders_a_write_with_no_registry() {
        let error = Error::NoRegistryToWrite {
            name: "Path".to_owned(),
        };
        assert_eq!(
            render_error(&error),
            "can't write Path: only Windows keeps environment variables in a registry"
        );
    }
}
