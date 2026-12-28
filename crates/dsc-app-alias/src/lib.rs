//! The decisions behind the `Dotfiles.Windows/AppExecutionAlias` DSC
//! resource, which removes an app execution alias: the reparse point an app
//! installs under `WindowsApps` so its command runs from any `PATH`. Reading
//! and deleting the path reaches it through `effects::Effects`.

use error::Error;
use std::path::{Path, PathBuf};

#[cfg(windows)]
pub mod alias;
pub mod effects;
pub mod error;
#[cfg(test)]
mod fixtures;
mod instance;
pub mod resource;

/// App execution aliases exist on Windows alone; elsewhere every call fails.
#[cfg(not(windows))]
pub mod alias {
    use super::Found;
    use crate::error::Error;
    use std::path::Path;

    /// # Errors
    ///
    /// Always, off Windows.
    pub fn find(path: &Path) -> Result<Found, Error> {
        Err(Error::OffWindows {
            path: path.to_owned(),
        })
    }
}

/// Where the alias `name` sits under `local_app_data`, the Local `AppData`
/// folder: Windows keeps every alias in `Microsoft\WindowsApps` there.
///
/// # Errors
///
/// When `name` is anything but one file name, such as a path, which would
/// reach outside that folder.
pub fn alias_path(local_app_data: &Path, name: &str) -> Result<PathBuf, Error> {
    /* Checked by character rather than by Path's components, which treat `\`
     * as a separator on Windows alone. Wildcards are refused too, since
     * FindFirstFileW reads them as a pattern and would match another file. */
    let file_name = !matches!(name, "" | "." | "..")
        && !name.contains(|character: char| {
            character.is_control() || r#"\/:*?<>"|"#.contains(character)
        });
    if file_name {
        Ok(local_app_data
            .join("Microsoft")
            .join("WindowsApps")
            .join(name))
    } else {
        Err(Error::NotAFileName {
            name: name.to_owned(),
        })
    }
}

/// What's at an alias's path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Found {
    Missing,
    /// An app execution alias.
    Alias,
    /// Anything else, such as a real executable, which the resource never
    /// touches.
    Other,
}

/// What `set` does about the path.
#[derive(Debug, PartialEq, Eq)]
pub enum Step {
    Leave,
    Remove,
}

/// Whether `found` satisfies an instance asking for an alias, or for none
/// when `exist` is false. Only an alias counts as one.
#[must_use]
pub fn in_desired_state(exist: bool, found: Found) -> bool {
    exist == (found == Found::Alias)
}

/// What `set` does to reach the instance's state from `found`.
///
/// # Errors
///
/// When the instance wants an alias that isn't there: only the app that owns
/// one can install it.
pub fn step(exist: bool, found: Found) -> Result<Step, Error> {
    match (exist, found) {
        (false, Found::Alias) => Ok(Step::Remove),
        (true, Found::Missing | Found::Other) => Err(Error::AliasUncreatable),
        (false, Found::Missing | Found::Other) | (true, Found::Alias) => Ok(Step::Leave),
    }
}

#[cfg(test)]
mod tests {
    use super::{Found, Step, alias_path, in_desired_state, step};
    use crate::error::Error;
    use std::path::Path;

    /* Expects Windows separators, which only Windows joins with. */
    #[cfg(windows)]
    #[test]
    fn keeps_an_alias_under_windows_apps() {
        assert_eq!(
            alias_path(Path::new(r"C:\Users\me\AppData\Local"), "wt.exe").ok(),
            Some(
                Path::new(r"C:\Users\me\AppData\Local\Microsoft\WindowsApps\wt.exe").to_path_buf()
            )
        );
    }

    #[test]
    fn refuses_a_name_that_reaches_another_folder() {
        assert!(matches!(
            alias_path(Path::new(r"C:\Users\me\AppData\Local"), r"..\wt.exe"),
            Err(Error::NotAFileName { name }) if name == r"..\wt.exe"
        ));
    }

    #[test]
    fn refuses_a_name_that_findfirstfile_reads_as_a_pattern() {
        for name in ["wt.ex?", "*", "w<t.exe", "w>t.exe", "w\"t.exe", "w|t.exe"] {
            assert!(
                matches!(
                    alias_path(Path::new(r"C:\Users\me\AppData\Local"), name),
                    Err(Error::NotAFileName { name: refused }) if refused == name
                ),
                "{name}"
            );
        }
    }

    #[test]
    fn refuses_a_name_with_a_control_character() {
        assert!(matches!(
            alias_path(Path::new(r"C:\Users\me\AppData\Local"), "wt\t.exe"),
            Err(Error::NotAFileName { name }) if name == "wt\t.exe"
        ));
    }

    #[test]
    fn refuses_an_absolute_path() {
        assert!(matches!(
            alias_path(
                Path::new(r"C:\Users\me\AppData\Local"),
                r"C:\Windows\wt.exe"
            ),
            Err(Error::NotAFileName { name }) if name == r"C:\Windows\wt.exe"
        ));
    }

    #[test]
    fn accepts_a_missing_alias_when_none_is_wanted() {
        assert!(in_desired_state(false, Found::Missing));
    }

    #[test]
    fn accepts_something_else_at_the_path_when_no_alias_is_wanted() {
        assert!(in_desired_state(false, Found::Other));
    }

    #[test]
    fn wants_an_alias_removed_when_none_is_wanted() {
        assert!(!in_desired_state(false, Found::Alias));
    }

    #[test]
    fn accepts_an_alias_when_one_is_wanted() {
        assert!(in_desired_state(true, Found::Alias));
    }

    #[test]
    fn wants_an_alias_where_something_else_is() {
        assert!(!in_desired_state(true, Found::Other));
    }

    #[test]
    fn removes_an_unwanted_alias() {
        assert_eq!(step(false, Found::Alias).ok(), Some(Step::Remove));
    }

    #[test]
    fn leaves_something_else_at_the_path() {
        assert_eq!(step(false, Found::Other).ok(), Some(Step::Leave));
    }

    #[test]
    fn leaves_a_wanted_alias() {
        assert_eq!(step(true, Found::Alias).ok(), Some(Step::Leave));
    }

    #[test]
    fn refuses_to_create_an_alias() {
        assert!(matches!(
            step(true, Found::Missing),
            Err(Error::AliasUncreatable)
        ));
    }

    #[test]
    fn refuses_to_create_an_alias_over_something_else() {
        assert!(matches!(
            step(true, Found::Other),
            Err(Error::AliasUncreatable)
        ));
    }
}
