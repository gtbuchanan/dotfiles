//! `dsc-shortcut`: the `Dotfiles.Windows/Shortcut` DSC resource, which owns
//! one shell link (`.lnk`) file. dsc runs it per instance as `get`, `test` or
//! `set`, passing the instance as JSON; see dsc-shortcut.dsc.resource.json
//! beside this crate's manifest.

use dotfiles_dsc_shortcut::effects::Effects;
use dotfiles_dsc_shortcut::error::{Access, Error};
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

/// `error` worded for dsc, which quotes it to whoever ran the configuration.
fn render_error(error: &Error) -> String {
    match error {
        Error::OffWindows { path, access } => {
            let verb = match access {
                Access::Read => "read",
                Access::Write => "write",
            };
            format!(
                "can't {verb} {}: dsc-shortcut manages Windows shortcuts only",
                path.display()
            )
        }
        Error::ParentUncreatable { path, source } => {
            format!("couldn't create {}: {source}", path.display())
        }
        Error::Undeletable { path, source } => {
            format!("couldn't remove {}: {source}", path.display())
        }
        #[cfg(windows)]
        Error::ComUnavailable { source } => format!("couldn't initialize COM: {source}"),
        #[cfg(windows)]
        Error::ShellLinkUncreatable { source } => format!("couldn't create a shell link: {source}"),
        #[cfg(windows)]
        Error::LinkUnloadable { path, source } => {
            format!("couldn't load {}: {source}", path.display())
        }
        #[cfg(windows)]
        Error::TargetUnreadable { path, source } => {
            format!("couldn't read {}: {source}", path.display())
        }
        #[cfg(windows)]
        Error::TargetRefused { source } => format!("couldn't set the link's target: {source}"),
        #[cfg(windows)]
        Error::LinkUnsavable { path, source } => {
            format!("couldn't save {}: {source}", path.display())
        }
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run("dsc-shortcut", &Shortcut::new(Live), render_error)
}

#[cfg(test)]
mod tests {
    use super::render_error;
    use dotfiles_dsc_shortcut::error::{Access, Error};
    use std::io;
    use std::path::PathBuf;

    #[test]
    fn words_a_write_off_windows() {
        let error = Error::OffWindows {
            path: PathBuf::from("Ping.lnk"),
            access: Access::Write,
        };
        assert_eq!(
            render_error(&error),
            "can't write Ping.lnk: dsc-shortcut manages Windows shortcuts only"
        );
    }

    #[test]
    fn words_an_uncreatable_directory() {
        let error = Error::ParentUncreatable {
            path: PathBuf::from("Links"),
            source: io::Error::other("access denied"),
        };
        assert_eq!(render_error(&error), "couldn't create Links: access denied");
    }

    #[test]
    fn words_an_undeletable_link() {
        let error = Error::Undeletable {
            path: PathBuf::from("Ping.lnk"),
            source: io::Error::other("access denied"),
        };
        assert_eq!(
            render_error(&error),
            "couldn't remove Ping.lnk: access denied"
        );
    }
}
