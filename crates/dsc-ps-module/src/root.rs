//! Where `Install-PSResource -Scope CurrentUser` puts modules, read from the
//! host. The binary's alone: the library takes the root as an argument.

use std::path::PathBuf;

/// The module root on Windows: under the Documents known folder, which a
/// host can redirect, such as to `OneDrive`.
#[cfg(windows)]
pub fn find() -> Result<PathBuf, String> {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::UI::Shell::{FOLDERID_Documents, SHGetKnownFolderPath};

    let mut path = std::ptr::null_mut();
    /* SAFETY: SHGetKnownFolderPath writes a NUL-terminated string it
     * allocates, which is read up to that NUL and then freed with the
     * allocator it names. */
    let documents = unsafe {
        let status =
            SHGetKnownFolderPath(&FOLDERID_Documents, 0, std::ptr::null_mut(), &raw mut path);
        let documents = (status >= 0).then(|| {
            let length = (0..usize::MAX)
                .take_while(|&index| *path.add(index) != 0)
                .count();
            PathBuf::from(OsString::from_wide(std::slice::from_raw_parts(
                path, length,
            )))
        });
        CoTaskMemFree(path.cast());
        documents.ok_or_else(|| format!("couldn't find the Documents folder: {status:#x}"))?
    };
    Ok(documents.join("PowerShell").join("Modules"))
}

/// The module root elsewhere.
#[cfg(not(windows))]
pub fn find() -> Result<PathBuf, String> {
    let home = std::env::var_os("HOME").ok_or("HOME isn't set")?;
    Ok(dotfiles_dsc_ps_module::wanted::unix_module_root(
        std::path::Path::new(&home),
    ))
}
