//! The fonts in a directory.

use crate::error::Error;
use crate::registry;
use std::ffi::OsStr;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

/// Whether `name` is a font's, by its extension.
fn is_font(name: &OsStr) -> bool {
    Path::new(name)
        .extension()
        .and_then(OsStr::to_str)
        .and_then(registry::kind)
        .is_some()
}

/// The names of the font files directly in `dir`, or none when `dir`
/// doesn't exist yet, as before a first install.
///
/// # Errors
///
/// When `dir` or an entry in it can't be read, or a font's name isn't valid
/// Unicode.
pub fn fonts(dir: &Path) -> Result<Vec<String>, Error> {
    let unreadable = |source| Error::DirectoryUnreadable {
        path: dir.to_owned(),
        source,
    };
    let entries = match fs::read_dir(dir) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        entries => entries.map_err(unreadable)?,
    };
    let mut fonts = Vec::new();
    for entry in entries {
        let entry = entry.map_err(unreadable)?;
        let name = entry.file_name();
        let is_file = entry
            .file_type()
            .map_err(|source| Error::EntryUninspectable {
                path: name.clone().into(),
                source,
            })?
            .is_file();
        if is_file && is_font(&name) {
            fonts.push(
                name.into_string()
                    .map_err(|name| Error::NotUnicode { path: name.into() })?,
            );
        }
    }
    Ok(fonts)
}

#[cfg(test)]
mod tests {
    use super::fonts;
    use std::fs;

    #[test]
    fn lists_no_files_in_a_directory_not_created_yet() {
        let dir = tempfile::tempdir().expect("a temporary directory");
        assert_eq!(fonts(&dir.path().join("missing")).ok(), Some(Vec::new()));
    }

    #[test]
    fn lists_the_files_but_not_the_directories() {
        let dir = tempfile::tempdir().expect("a temporary directory");
        fs::write(dir.path().join("Mono.ttf"), "").expect("a file");
        fs::create_dir(dir.path().join("sub")).expect("a directory");
        assert_eq!(fonts(dir.path()).ok(), Some(vec!["Mono.ttf".to_owned()]));
    }

    #[test]
    fn lists_the_fonts_but_not_other_files() {
        let dir = tempfile::tempdir().expect("a temporary directory");
        fs::write(dir.path().join("Mono.ttf"), "").expect("a font");
        fs::write(dir.path().join("README.md"), "").expect("a file");
        assert_eq!(fonts(dir.path()).ok(), Some(vec!["Mono.ttf".to_owned()]));
    }

    /* Linux file systems store any bytes as a name; APFS refuses a name that
    isn't UTF-8, so on macOS no such file can exist. */
    #[cfg(any(target_os = "linux", target_os = "android"))]
    #[test]
    fn skips_a_non_unicode_name_that_is_no_font() {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;

        let dir = tempfile::tempdir().expect("a temporary directory");
        fs::write(dir.path().join(OsStr::from_bytes(b"notes-\xff.txt")), "").expect("a file");
        assert_eq!(fonts(dir.path()).ok(), Some(Vec::new()));
    }
}
