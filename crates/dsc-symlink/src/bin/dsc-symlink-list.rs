//! `dsc-symlink-list`: the `Dotfiles/SymlinkList` DSC resource, which keeps a
//! directory holding one link per qualifying child of a source directory.
//! dsc runs it per instance as `get`, `test` or `set`, passing the instance as
//! JSON; see dsc-symlink-list.dsc.resource.json beside this crate's manifest.

use dotfiles_dsc_resource::Log;
use dotfiles_dsc_symlink::error::Error;
use dotfiles_dsc_symlink::list::Warning;
use dotfiles_dsc_symlink::list::resource::SymlinkList;
use dotfiles_dsc_symlink::{Found, effects, link, list};
use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::process::ExitCode;

/// The name dsc knows the resource by, which its messages carry.
const NAME: &str = "dsc-symlink-list";

const LOG: Log = Log::new(NAME);

/// The resource's effects as the binary has them: the file system, links
/// on disk, and warnings on stderr where dsc reads them.
struct Live;

impl effects::Effects for Live {
    fn find(&self, path: &Path) -> Result<Found, Error> {
        link::find(path)
    }

    fn create(&self, path: &Path, target: &Path) -> Result<(), Error> {
        link::create(path, target)
    }

    fn remove(&self, path: &Path) -> Result<(), Error> {
        link::remove(path)
    }
}

impl list::effects::Effects for Live {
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
        LOG.warn(&render_warning(warning));
    }
}

/// What `warning` reads as on stderr.
fn render_warning(warning: &Warning) -> String {
    match warning {
        Warning::NameTaken { link, source } => format!(
            "left {} alone: it isn't a link into {}",
            link.display(),
            source.display()
        ),
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run(
        NAME,
        &SymlinkList::new(Live),
        dotfiles_dsc_resource::render_chain,
    )
}
