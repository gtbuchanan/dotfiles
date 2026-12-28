//! What the repo's DSC resources that install a download share: fetching it,
//! checking its digest, unpacking it, and swapping it into an install
//! directory beside a record of what was installed.

pub mod digest;
pub mod error;
pub mod fetch;
pub mod render;
pub mod swap;
pub mod unpack;

use digest::Digest;
use error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use unpack::Unpack;

/// Where an update stages its work: beside the install directory, so that
/// moving files into it is a rename on the same volume.
fn scratch(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

/// Downloads `url`, checks it against `digest`, unpacks it, and
/// swaps it into `target`, recording `record` in the file `stamp`.
///
/// # Errors
///
/// When any step fails. The scratch files are removed either way.
pub fn update(
    target: &Path,
    stamp: &str,
    url: &str,
    digest: &Digest,
    unpack: &Unpack,
    record: &str,
) -> Result<(), Error> {
    let download = scratch(target, ".download");
    let staging = scratch(target, ".staging");
    let _ = fs::remove_dir_all(&staging);
    fs::create_dir_all(&staging).map_err(|source| Error::StagingUncreatable { source })?;
    let installed = fetch::download(url, &download, digest)
        .and_then(|()| match unpack {
            Unpack::Archive { strip } => fetch::extract(&download, &staging, *strip),
            Unpack::Executable { name } => {
                unpack::place(&download, &staging, name).map_err(|source| {
                    Error::ExecutableUnplaceable {
                        name: name.clone(),
                        source,
                    }
                })
            }
        })
        .and_then(|()| swap::install(&staging, target, stamp, record).map_err(Error::SwapFailed));
    let _ = fs::remove_file(&download);
    let _ = fs::remove_dir_all(&staging);
    installed
}
