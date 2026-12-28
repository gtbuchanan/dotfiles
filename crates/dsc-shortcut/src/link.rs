//! Shell link (`.lnk`) files, read and written through the shell's own
//! `IShellLinkW`, so a link carries what Explorer and Windows Search expect.

use crate::error::Error;
use std::path::Path;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, IPersistFile,
    STGM_READ,
};
use windows::Win32::UI::Shell::{IShellLinkW, SLGP_RAWPATH, ShellLink};
use windows::core::{HSTRING, Interface};

/// A new, empty shell link, with COM initialized on this thread for it.
fn shell_link() -> Result<IShellLinkW, Error> {
    /* S_FALSE, COM already initialized on this thread, is success too. */
    // SAFETY: no reserved argument is passed; COM stays initialized for the
    // rest of the thread, which owns every link this module creates.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }
        .ok()
        .map_err(|source| Error::ComUnavailable { source })?;
    // SAFETY: ShellLink is the shell's own class, created in process.
    unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER) }
        .map_err(|source| Error::ShellLinkUncreatable { source })
}

/// The target `path` links to, or none when there's no file at `path`.
///
/// # Errors
///
/// When `path` exists and the shell can't load it as a link.
pub fn target(path: &Path) -> Result<Option<String>, Error> {
    if !path.exists() {
        return Ok(None);
    }
    let link = shell_link()?;
    let loaded = link.cast::<IPersistFile>().and_then(|file| {
        // SAFETY: the path is a valid NUL-terminated wide string.
        unsafe { file.Load(&HSTRING::from(path), STGM_READ) }
    });
    loaded.map_err(|source| Error::LinkUnloadable {
        path: path.to_owned(),
        source,
    })?;
    /* The longest path Windows supports, the terminating NUL included. */
    let mut buffer = vec![0u16; 32_768];
    // SAFETY: GetPath writes at most `buffer.len()` units, NUL-terminated,
    // and a null find-data pointer asks for none.
    unsafe {
        link.GetPath(
            &mut buffer,
            std::ptr::null_mut(),
            u32::try_from(SLGP_RAWPATH.0).unwrap_or_default(),
        )
    }
    .map_err(|source| Error::TargetUnreadable {
        path: path.to_owned(),
        source,
    })?;
    let length = buffer.iter().position(|&unit| unit == 0).unwrap_or(0);
    Ok(Some(String::from_utf16_lossy(&buffer[..length])))
}

/// Writes a link at `path` to `target`, replacing any file there.
///
/// # Errors
///
/// When the shell can't create the link or save it.
pub fn write(path: &Path, target: &str) -> Result<(), Error> {
    let link = shell_link()?;
    // SAFETY: the target is a valid NUL-terminated wide string.
    unsafe { link.SetPath(&HSTRING::from(target)) }
        .map_err(|source| Error::TargetRefused { source })?;
    let saved = link.cast::<IPersistFile>().and_then(|file| {
        // SAFETY: the path is a valid NUL-terminated wide string.
        unsafe { file.Save(&HSTRING::from(path), true) }
    });
    saved.map_err(|source| Error::LinkUnsavable {
        path: path.to_owned(),
        source,
    })
}

#[cfg(test)]
mod tests {
    use super::{target, write};
    use std::path::PathBuf;
    use tempfile::TempDir;

    /// A link path in a fresh directory, and a target that exists, since the
    /// shell resolves a link's target when it saves.
    fn fixture() -> (TempDir, PathBuf, String) {
        let dir = tempfile::tempdir().unwrap();
        let link = dir.path().join("Ping.lnk");
        let system = std::env::var("SystemRoot").unwrap();
        let ping = format!(r"{system}\System32\PING.EXE");
        (dir, link, ping)
    }

    #[test]
    fn reads_a_missing_link_as_none() {
        let (_dir, link, _) = fixture();
        assert_eq!(target(&link).unwrap(), None);
    }

    #[test]
    fn reads_back_the_target_it_wrote() {
        let (_dir, link, ping) = fixture();
        write(&link, &ping).unwrap();
        assert_eq!(
            target(&link).unwrap().map(|found| found.to_lowercase()),
            Some(ping.to_lowercase())
        );
    }

    #[test]
    fn replaces_the_target_of_an_existing_link() {
        let (dir, link, ping) = fixture();
        let other = dir.path().join("other.exe");
        std::fs::write(&other, b"").unwrap();
        write(&link, &other.to_string_lossy()).unwrap();
        write(&link, &ping).unwrap();
        assert_eq!(
            target(&link).unwrap().map(|found| found.to_lowercase()),
            Some(ping.to_lowercase())
        );
    }
}
