//! How an asset becomes the files of an install: extracted, when it is an
//! archive, or installed as it is, when it is a bare executable.

use crate::error::Error;
use std::fs;
use std::io;
use std::path::Path;

/// What to do with a downloaded asset.
#[derive(Debug, PartialEq, Eq)]
pub enum Unpack {
    /// Extract it, dropping this many leading components of each path.
    Archive { strip: u32 },
    /// Install it as an executable file with this name.
    Executable { name: String },
}

/// The unpacking an instance asks for: `executable` names a bare executable,
/// and `strip` the components to drop from an archive.
///
/// # Errors
///
/// When both are given, since a bare executable has no paths to strip.
pub fn unpack(strip: Option<u32>, executable: Option<&str>) -> Result<Unpack, Error> {
    match (strip, executable) {
        (Some(_), Some(_)) => Err(Error::StripOnExecutable),
        (strip, None) => Ok(Unpack::Archive {
            strip: strip.unwrap_or(0),
        }),
        (None, Some(name)) => Ok(Unpack::Executable {
            name: name.to_owned(),
        }),
    }
}

/// Installs the downloaded `file` into `directory` as the executable `name`.
///
/// # Errors
///
/// When the file can't be moved or made executable.
pub fn place(file: &Path, directory: &Path, name: &str) -> io::Result<()> {
    let placed = directory.join(name);
    fs::rename(file, &placed)?;
    /* Windows runs a file by its extension, not a mode bit. */
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&placed, fs::Permissions::from_mode(0o755))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{Unpack, place, unpack};
    use crate::error::Error;
    use std::fs;

    #[test]
    fn extracts_an_archive_whole_by_default() {
        assert_eq!(unpack(None, None).ok(), Some(Unpack::Archive { strip: 0 }));
    }

    #[test]
    fn strips_an_archive_s_leading_components() {
        assert_eq!(
            unpack(Some(2), None).ok(),
            Some(Unpack::Archive { strip: 2 })
        );
    }

    #[test]
    fn installs_a_bare_executable_under_its_name() {
        assert_eq!(
            unpack(None, Some("pkl")).ok(),
            Some(Unpack::Executable {
                name: "pkl".to_owned()
            })
        );
    }

    #[test]
    fn rejects_stripping_a_bare_executable() {
        assert!(matches!(
            unpack(Some(1), Some("pkl")),
            Err(Error::StripOnExecutable)
        ));
    }

    #[test]
    fn places_the_download_under_its_name() {
        let root = tempfile::tempdir().expect("a temporary directory");
        let download = root.path().join("pkl.download");
        fs::write(&download, "binary").expect("a download");
        let staging = root.path().join("staging");
        fs::create_dir(&staging).expect("a staging directory");
        place(&download, &staging, "pkl").expect("placed");
        assert_eq!(
            fs::read_to_string(staging.join("pkl")).ok(),
            Some("binary".to_owned())
        );
    }

    #[cfg(unix)]
    #[test]
    fn makes_the_placed_file_executable() {
        use std::os::unix::fs::PermissionsExt;
        let root = tempfile::tempdir().expect("a temporary directory");
        let download = root.path().join("pkl.download");
        fs::write(&download, "binary").expect("a download");
        place(&download, root.path(), "pkl").expect("placed");
        let mode = fs::metadata(root.path().join("pkl"))
            .expect("the placed file")
            .permissions()
            .mode();
        assert_eq!(mode & 0o111, 0o111);
    }
}
