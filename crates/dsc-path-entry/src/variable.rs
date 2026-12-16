//! A user or machine environment variable in the registry, read and written
//! as a list of entries, and `%NAME%` expanded the way Windows expands it.

use serde::{Deserialize, Serialize};

/// Whose variable an instance manages.
#[derive(Clone, Copy, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Scope {
    #[default]
    CurrentUser,
    AllUsers,
}

#[cfg(windows)]
mod registry {
    use super::Scope;
    use dotfiles_dsc_path_entry::split;
    use std::io::ErrorKind;
    use winreg::RegKey;
    use winreg::enums::{
        HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WRITE, REG_EXPAND_SZ, REG_SZ,
    };
    use winreg::types::ToRegValue;

    fn open(scope: Scope, access: u32) -> Result<RegKey, String> {
        let (root, path) = match scope {
            Scope::CurrentUser => (HKEY_CURRENT_USER, "Environment"),
            Scope::AllUsers => (
                HKEY_LOCAL_MACHINE,
                r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment",
            ),
        };
        RegKey::predef(root)
            .open_subkey_with_flags(path, access)
            .map_err(|error| format!("couldn't open {path}: {error}"))
    }

    /// The variable's entries as stored, `%NAME%` unexpanded: winreg reads a
    /// `REG_EXPAND_SZ` as written. None when the variable doesn't exist.
    pub fn read(scope: Scope, name: &str) -> Result<Vec<String>, String> {
        match open(scope, KEY_READ)?.get_value::<String, _>(name) {
            Ok(value) => Ok(split(&value)),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(Vec::new()),
            Err(error) => Err(format!("couldn't read {name}: {error}")),
        }
    }

    /// Stores `entries` as the variable. It keeps an existing `REG_SZ` unless
    /// an entry now names a variable, which only `REG_EXPAND_SZ` expands.
    pub fn write(scope: Scope, name: &str, entries: &[String]) -> Result<(), String> {
        let key = open(scope, KEY_READ | KEY_WRITE)?;
        let plain = key
            .get_raw_value(name)
            .is_ok_and(|value| value.vtype == REG_SZ);
        let joined = entries.join(";");
        let mut value = joined.to_reg_value();
        if !plain || entries.iter().any(|entry| entry.contains('%')) {
            value.vtype = REG_EXPAND_SZ;
        }
        key.set_raw_value(name, &value)
            .map_err(|error| format!("couldn't write {name}: {error}"))
    }

    /// `entry` expanded by Windows itself, so it matches the registry's own
    /// semantics; `entry` unchanged if Windows can't expand it.
    pub fn expand(entry: &str) -> String {
        use windows_sys::Win32::System::Environment::ExpandEnvironmentStringsW;

        let source: Vec<u16> = entry.encode_utf16().chain(std::iter::once(0)).collect();
        /* The first call sizes the buffer, the terminating NUL included. */
        // SAFETY: `source` is NUL-terminated; a zero-length null buffer only
        // asks for the size.
        let size = unsafe { ExpandEnvironmentStringsW(source.as_ptr(), std::ptr::null_mut(), 0) };
        if size == 0 {
            return entry.to_owned();
        }
        let mut buffer = vec![0u16; size as usize];
        // SAFETY: `buffer` holds exactly the `size` units Windows asked for.
        let written =
            unsafe { ExpandEnvironmentStringsW(source.as_ptr(), buffer.as_mut_ptr(), size) };
        if written == 0 || written > size {
            return entry.to_owned();
        }
        String::from_utf16_lossy(&buffer[..written as usize - 1])
    }
}

#[cfg(windows)]
pub use registry::{expand, read, write};

#[cfg(not(windows))]
pub fn read(_scope: Scope, name: &str) -> Result<Vec<String>, String> {
    Err(format!(
        "can't read {name}: dsc-path-entry manages Windows variables only"
    ))
}

#[cfg(not(windows))]
pub fn write(_scope: Scope, name: &str, _entries: &[String]) -> Result<(), String> {
    Err(format!(
        "can't write {name}: dsc-path-entry manages Windows variables only"
    ))
}

#[cfg(not(windows))]
pub fn expand(entry: &str) -> String {
    entry.to_owned()
}
