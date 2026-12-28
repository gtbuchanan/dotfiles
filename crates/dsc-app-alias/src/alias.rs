//! What's at a path, read without following a reparse point there.

use super::Found;
use crate::error::Error;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use windows_sys::Win32::Foundation::{
    ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, GetLastError, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_REPARSE_POINT, FindClose, FindFirstFileW, WIN32_FIND_DATAW,
};

/// The reparse tag of an app execution alias, `IO_REPARSE_TAG_APPEXECLINK`
/// in `winnt.h`.
const APP_EXEC_LINK: u32 = 0x8000_001B;

/// What's at `path`. `FindFirstFileW` reports a reparse point's tag without
/// opening it, which an alias refuses to anything but the app launcher.
///
/// # Errors
///
/// When `path` can't be read for a reason other than its absence.
pub fn find(path: &Path) -> Result<Found, Error> {
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    /* SAFETY: all zeroes is a valid WIN32_FIND_DATAW, which FindFirstFileW
     * fills in. */
    let mut data: WIN32_FIND_DATAW = unsafe { std::mem::zeroed() };
    /* SAFETY: `wide` is NUL-terminated, and the handle is closed below. */
    let handle = unsafe { FindFirstFileW(wide.as_ptr(), &raw mut data) };
    if handle == INVALID_HANDLE_VALUE {
        /* SAFETY: reads this thread's last error, which nothing has reset. */
        let error = unsafe { GetLastError() };
        return if error == ERROR_FILE_NOT_FOUND || error == ERROR_PATH_NOT_FOUND {
            Ok(Found::Missing)
        } else {
            Err(Error::Unreadable {
                path: path.to_owned(),
                source: std::io::Error::from_raw_os_error(i32::try_from(error).unwrap_or(i32::MAX)),
            })
        };
    }
    /* SAFETY: the handle came from FindFirstFileW above. */
    unsafe { FindClose(handle) };
    /* dwReserved0 holds the reparse tag when the entry is a reparse point. */
    let alias = data.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0
        && data.dwReserved0 == APP_EXEC_LINK;
    Ok(if alias { Found::Alias } else { Found::Other })
}

#[cfg(test)]
mod tests {
    use super::find;
    use crate::Found;

    #[test]
    fn finds_nothing_at_a_missing_path() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(find(&dir.path().join("wt.exe")).ok(), Some(Found::Missing));
    }

    #[test]
    fn finds_a_regular_file_that_is_no_alias() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("wt.exe");
        std::fs::write(&path, b"").unwrap();
        assert_eq!(find(&path).ok(), Some(Found::Other));
    }
}
