//! `dsc-file-purge`: the `Dotfiles/FilePurge` DSC resource, which keeps one
//! directory free of files with one extension. dsc runs it per instance as
//! `get`, `test` or `set`, passing the instance as JSON; see
//! dsc-file-purge.dsc.resource.json beside this crate's manifest.

use dotfiles_dsc_file_purge::effects::Effects;
use dotfiles_dsc_file_purge::error::Error;
use dotfiles_dsc_file_purge::event::Event;
use dotfiles_dsc_file_purge::matching;
use dotfiles_dsc_file_purge::resource::FilePurge;
use dotfiles_dsc_resource::Log;
use std::fs;
use std::io;
use std::path::Path;
use std::process::ExitCode;

/// The name dsc knows the resource by, which its messages carry.
const NAME: &str = "dsc-file-purge";

const LOG: Log = Log::new(NAME);

/// `event` as the line dsc shows.
fn render(event: &Event) -> String {
    match event {
        Event::Refused { path } => format!("not allowed to delete {}", path.display()),
    }
}

/// `error` as the line dsc shows.
fn render_error(error: &Error) -> String {
    match error {
        Error::DirectoryUnreadable { directory, source } => {
            format!("couldn't read {}: {source}", directory.display())
        }
        Error::Undeletable { path, source } => {
            format!("couldn't delete {}: {source}", path.display())
        }
    }
}

/// The resource's effects as the binary has them: the file system, and
/// trace lines on stderr where dsc reads them.
struct Live;

impl Effects for Live {
    fn matching(&self, directory: &Path, extension: &str) -> Result<Vec<String>, Error> {
        matching(directory, extension)
    }

    fn remove(&self, path: &Path) -> io::Result<()> {
        fs::remove_file(path)
    }

    fn report(&self, event: Event) {
        LOG.warn(&render(&event));
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run(NAME, &FilePurge::new(Live), render_error)
}

#[cfg(test)]
mod tests {
    use super::render_error;
    use dotfiles_dsc_file_purge::error::Error;
    use std::io;
    use std::path::PathBuf;

    #[test]
    fn words_an_unreadable_directory() {
        assert_eq!(
            render_error(&Error::DirectoryUnreadable {
                directory: PathBuf::from("desktop"),
                source: io::Error::other("disk gone")
            }),
            "couldn't read desktop: disk gone"
        );
    }

    #[test]
    fn words_a_file_it_couldnt_delete() {
        assert_eq!(
            render_error(&Error::Undeletable {
                path: PathBuf::from("a.lnk"),
                source: io::Error::other("disk gone")
            }),
            "couldn't delete a.lnk: disk gone"
        );
    }
}
