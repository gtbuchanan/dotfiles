//! A user or machine environment variable in the registry, read and written
//! as a list of entries, and `%NAME%` expanded the way Windows expands it.
//! Off Windows, reading and writing fail and expanding leaves an entry as
//! it is.

use serde::{Deserialize, Serialize};
use std::io;

/// Why reading or writing a variable is refused off Windows.
const NO_REGISTRY: &str = "only Windows keeps environment variables in a registry";

/// Why a variable couldn't be read or written.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The registry key holding the variables wouldn't open.
    #[error("couldn't open {path}: {source}")]
    KeyUnopenable {
        path: &'static str,
        source: io::Error,
    },
    /// The variable `name` couldn't be read from the key.
    #[error("couldn't read {name}: {source}")]
    VariableUnreadable { name: String, source: io::Error },
    /// The variable `name` couldn't be written to the key.
    #[error("couldn't write {name}: {source}")]
    VariableUnwritable { name: String, source: io::Error },
    /// The variable `name` was to be read where there is no registry.
    #[error("can't read {name}: {NO_REGISTRY}")]
    NoRegistryToRead { name: String },
    /// The variable `name` was to be written where there is no registry.
    #[error("can't write {name}: {NO_REGISTRY}")]
    NoRegistryToWrite { name: String },
}

/// The entries of a `;`-separated variable, without empty ones.
#[must_use]
pub fn split(value: &str) -> Vec<String> {
    value
        .split(';')
        .filter(|entry| !entry.is_empty())
        .map(String::from)
        .collect()
}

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
    use super::{Error, Scope, split};
    use std::io::ErrorKind;
    use winreg::RegKey;
    use winreg::enums::{
        HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WRITE, REG_EXPAND_SZ, REG_SZ,
    };
    use winreg::types::ToRegValue;

    fn open(scope: Scope, access: u32) -> Result<RegKey, Error> {
        let (root, path) = match scope {
            Scope::CurrentUser => (HKEY_CURRENT_USER, "Environment"),
            Scope::AllUsers => (
                HKEY_LOCAL_MACHINE,
                r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment",
            ),
        };
        RegKey::predef(root)
            .open_subkey_with_flags(path, access)
            .map_err(|source| Error::KeyUnopenable { path, source })
    }

    /// The variable's entries as stored, `%NAME%` unexpanded: winreg reads a
    /// `REG_EXPAND_SZ` as written. None when the variable doesn't exist.
    ///
    /// # Errors
    ///
    /// When the key can't be opened or the value can't be read.
    pub fn read(scope: Scope, name: &str) -> Result<Vec<String>, Error> {
        match open(scope, KEY_READ)?.get_value::<String, _>(name) {
            Ok(value) => Ok(split(&value)),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(Vec::new()),
            Err(source) => Err(Error::VariableUnreadable {
                name: name.to_owned(),
                source,
            }),
        }
    }

    /// Stores `entries` as the variable. It keeps an existing `REG_SZ` unless
    /// an entry now names a variable, which only `REG_EXPAND_SZ` expands.
    ///
    /// # Errors
    ///
    /// When the key can't be opened for writing or the value can't be set.
    pub fn write(scope: Scope, name: &str, entries: &[String]) -> Result<(), Error> {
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
            .map_err(|source| Error::VariableUnwritable {
                name: name.to_owned(),
                source,
            })
    }

    /// `entry` expanded by Windows itself, so it matches the registry's own
    /// semantics; `entry` unchanged if Windows can't expand it.
    #[must_use]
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

/// The variable's entries, as on Windows.
///
/// # Errors
///
/// Always: only Windows keeps environment variables in a registry.
#[cfg(not(windows))]
pub fn read(_scope: Scope, name: &str) -> Result<Vec<String>, Error> {
    Err(Error::NoRegistryToRead {
        name: name.to_owned(),
    })
}

/// Stores `entries` as the variable, as on Windows.
///
/// # Errors
///
/// Always: only Windows keeps environment variables in a registry.
#[cfg(not(windows))]
pub fn write(_scope: Scope, name: &str, _entries: &[String]) -> Result<(), Error> {
    Err(Error::NoRegistryToWrite {
        name: name.to_owned(),
    })
}

/// `entry` unchanged: only Windows expands `%NAME%`.
#[cfg(not(windows))]
#[must_use]
pub fn expand(entry: &str) -> String {
    entry.to_owned()
}

#[cfg(test)]
mod tests {
    use super::{Error, split};
    use std::io;

    #[test]
    fn words_an_unopenable_key() {
        let error = Error::KeyUnopenable {
            path: "Environment",
            source: io::Error::other("access denied"),
        };
        assert_eq!(
            error.to_string(),
            "couldn't open Environment: access denied"
        );
    }

    #[test]
    fn words_an_unreadable_variable() {
        let error = Error::VariableUnreadable {
            name: "Path".to_owned(),
            source: io::Error::other("access denied"),
        };
        assert_eq!(error.to_string(), "couldn't read Path: access denied");
    }

    #[test]
    fn words_an_unwritable_variable() {
        let error = Error::VariableUnwritable {
            name: "Path".to_owned(),
            source: io::Error::other("access denied"),
        };
        assert_eq!(error.to_string(), "couldn't write Path: access denied");
    }

    #[test]
    fn words_a_read_with_no_registry() {
        let error = Error::NoRegistryToRead {
            name: "Path".to_owned(),
        };
        assert_eq!(
            error.to_string(),
            "can't read Path: only Windows keeps environment variables in a registry"
        );
    }

    #[test]
    fn words_a_write_with_no_registry() {
        let error = Error::NoRegistryToWrite {
            name: "Path".to_owned(),
        };
        assert_eq!(
            error.to_string(),
            "can't write Path: only Windows keeps environment variables in a registry"
        );
    }

    #[test]
    fn keeps_the_io_error_as_its_source() {
        let error = Error::VariableUnreadable {
            name: "Path".to_owned(),
            source: io::Error::other("access denied"),
        };
        assert_eq!(
            std::error::Error::source(&error).map(ToString::to_string),
            Some("access denied".to_owned())
        );
    }

    fn entries(entries: &[&str]) -> Vec<String> {
        entries.iter().map(|&entry| entry.to_owned()).collect()
    }

    #[test]
    fn splits_a_variable_at_each_semicolon() {
        assert_eq!(
            split(r"C:\Git\cmd;%PROGRAMFILES%\Vim"),
            entries(&[r"C:\Git\cmd", r"%PROGRAMFILES%\Vim"])
        );
    }

    #[test]
    fn drops_empty_entries() {
        assert_eq!(split(r";C:\a;;C:\b;"), entries(&[r"C:\a", r"C:\b"]));
    }

    #[test]
    fn splits_an_empty_variable_into_no_entries() {
        assert_eq!(split(""), Vec::<String>::new());
    }

    #[cfg(not(windows))]
    mod off_windows {
        use crate::{Error, Scope, expand, read, write};

        #[test]
        fn refuses_to_read_a_variable() {
            assert!(matches!(
                read(Scope::CurrentUser, "Path"),
                Err(Error::NoRegistryToRead { name }) if name == "Path"
            ));
        }

        #[test]
        fn refuses_to_write_a_variable() {
            assert!(matches!(
                write(Scope::CurrentUser, "Path", &[]),
                Err(Error::NoRegistryToWrite { name }) if name == "Path"
            ));
        }

        #[test]
        fn leaves_an_entry_unexpanded() {
            assert_eq!(expand(r"%PROGRAMFILES%\Vim"), r"%PROGRAMFILES%\Vim");
        }
    }

    #[cfg(windows)]
    mod on_windows {
        use crate::{Scope, expand, read, write};
        use std::sync::atomic::{AtomicUsize, Ordering};
        use winreg::RegKey;
        use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_EXPAND_SZ, REG_SZ};

        /// A user variable no one else uses, deleted when dropped, so a test
        /// that panics still leaves the registry as it found it.
        struct Variable(String);

        impl Variable {
            fn new() -> Self {
                static NEXT: AtomicUsize = AtomicUsize::new(0);
                Self(format!(
                    "DOTFILES_WIN_ENV_TEST_{}_{}",
                    std::process::id(),
                    NEXT.fetch_add(1, Ordering::Relaxed)
                ))
            }

            fn key() -> RegKey {
                RegKey::predef(HKEY_CURRENT_USER)
                    .open_subkey_with_flags("Environment", KEY_READ | KEY_WRITE)
                    .unwrap()
            }

            /// The value's registry type, as stored.
            fn kind(&self) -> winreg::enums::RegType {
                Self::key().get_raw_value(&self.0).unwrap().vtype
            }
        }

        impl Drop for Variable {
            fn drop(&mut self) {
                let _ = Self::key().delete_value(&self.0);
            }
        }

        fn entries(entries: &[&str]) -> Vec<String> {
            entries.iter().map(|&entry| entry.to_owned()).collect()
        }

        #[test]
        fn expands_a_variable_as_windows_does() {
            assert_eq!(
                expand(r"%SystemRoot%\System32"),
                format!(r"{}\System32", std::env::var("SystemRoot").unwrap())
            );
        }

        #[test]
        fn reads_a_missing_variable_as_no_entries() {
            let variable = Variable::new();
            assert_eq!(read(Scope::CurrentUser, &variable.0).ok(), Some(Vec::new()));
        }

        #[test]
        fn reads_back_the_entries_it_wrote() {
            let variable = Variable::new();
            let written = entries(&[r"C:\a", r"%SystemRoot%\b"]);

            write(Scope::CurrentUser, &variable.0, &written).unwrap();

            assert_eq!(read(Scope::CurrentUser, &variable.0).ok(), Some(written));
        }

        #[test]
        fn keeps_a_plain_variable_plain() {
            let variable = Variable::new();
            Variable::key().set_value(&variable.0, &"C:\\a").unwrap();

            write(
                Scope::CurrentUser,
                &variable.0,
                &entries(&[r"C:\a", r"C:\b"]),
            )
            .unwrap();

            assert_eq!(variable.kind(), REG_SZ);
        }

        #[test]
        fn makes_a_plain_variable_expandable_once_an_entry_names_a_variable() {
            let variable = Variable::new();
            Variable::key().set_value(&variable.0, &"C:\\a").unwrap();

            write(
                Scope::CurrentUser,
                &variable.0,
                &entries(&[r"C:\a", r"%SystemRoot%\b"]),
            )
            .unwrap();

            assert_eq!(variable.kind(), REG_EXPAND_SZ);
        }

        #[test]
        fn writes_a_new_variable_as_expandable() {
            let variable = Variable::new();

            write(Scope::CurrentUser, &variable.0, &entries(&[r"C:\a"])).unwrap();

            assert_eq!(variable.kind(), REG_EXPAND_SZ);
        }
    }
}
