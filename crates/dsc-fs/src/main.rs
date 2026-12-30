//! `dsc-fs`: the filesystem DSC resources, one binary bundling them. dsc runs
//! each type under its subcommand, per instance, as `get`, `test` or `set`,
//! passing the instance as JSON:
//!
//! - `symlink`, the `Dotfiles/Symlink` resource, owns one symbolic link.
//! - `symlink-list`, the `Dotfiles/SymlinkList` resource, keeps a directory
//!   holding one link per qualifying child of a source directory.
//! - `file-purge`, the `Dotfiles/FilePurge` resource, keeps a directory free
//!   of files with one extension.
//!
//! `dsc-fs manifest` prints the manifests dsc discovers them by.

use dotfiles_dsc_fs::file_purge::event::Event;
use dotfiles_dsc_fs::file_purge::resource::FilePurge;
use dotfiles_dsc_fs::symlink::resource::Symlink;
use dotfiles_dsc_fs::symlink::{Error, Found};
use dotfiles_dsc_fs::symlink_list::Warning;
use dotfiles_dsc_fs::symlink_list::resource::SymlinkList;
use dotfiles_dsc_fs::{file_purge, symlink, symlink_list};
use dotfiles_dsc_resource::Log;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;
use std::process::ExitCode;

const NAME: &str = env!("CARGO_BIN_NAME");

const LOG: Log = Log::new(NAME);

/// The resource's effects as the binary has them: the file system, links
/// on disk, and warnings on stderr where dsc reads them.
struct Live;

impl symlink::effects::Effects for Live {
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

impl symlink_list::effects::Effects for Live {
    fn entries(&self, dir: &Path) -> Result<Vec<String>, Error> {
        let entries = match fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(source) => {
                return Err(Error::Unreadable {
                    path: dir.to_owned(),
                    source,
                });
            }
        };
        entries
            .map(|entry| {
                entry
                    .map(|entry| entry.file_name().to_string_lossy().into_owned())
                    .map_err(|source| Error::Unreadable {
                        path: dir.to_owned(),
                        source,
                    })
            })
            .collect()
    }

    fn is_dir(&self, path: &Path) -> bool {
        path.is_dir()
    }

    fn is_file(&self, path: &Path) -> bool {
        path.is_file()
    }

    fn warn(&self, warning: &Warning) {
        LOG.warn(&warning.to_string());
    }
}

impl file_purge::effects::Effects for Live {
    fn matching(
        &self,
        directory: &Path,
        extension: &str,
    ) -> Result<Vec<String>, file_purge::error::Error> {
        file_purge::matching(directory, extension)
    }

    fn remove(&self, path: &Path) -> io::Result<()> {
        fs::remove_file(path)
    }

    fn report(&self, event: Event) {
        LOG.warn(&render(&event));
    }
}

/// `event` as the line dsc shows.
fn render(event: &Event) -> String {
    match event {
        Event::Refused { path } => format!("not allowed to delete {}", path.display()),
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run!(
        dotfiles_dsc_resource::render_chain;
        &Symlink::new(Live),
        &SymlinkList::new(Live),
        &FilePurge::new(Live),
    )
}
