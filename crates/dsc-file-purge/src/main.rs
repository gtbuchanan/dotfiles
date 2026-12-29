//! `dsc-file-purge`: the `Dotfiles/FilePurge` DSC resource, which keeps one
//! directory free of files with one extension. dsc runs it per instance as
//! `get`, `test` or `set`, passing the instance as JSON.
//! `dsc-file-purge manifest` prints the resource manifest dsc discovers it by.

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
    dotfiles_dsc_resource::run_with_manifest(
        NAME,
        env!("CARGO_PKG_VERSION"),
        &FilePurge::new(Live),
        dotfiles_dsc_resource::render_chain,
    )
}
