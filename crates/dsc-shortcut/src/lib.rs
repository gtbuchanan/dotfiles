//! The decisions behind the `Dotfiles.Windows/Shortcut` DSC resource, which
//! owns one shell link (`.lnk`) file. Reading and writing the link reaches
//! it through `effects::Effects`.

pub mod effects;
pub mod error;
#[cfg(test)]
mod fixtures;
mod instance;
mod plan;
pub mod resource;

#[cfg(windows)]
pub mod link;

/// Shell links exist on Windows alone; elsewhere every call fails.
#[cfg(not(windows))]
pub mod link {
    use crate::error::{Access, Error};
    use std::path::Path;

    /// # Errors
    ///
    /// Always, off Windows.
    pub fn target(path: &Path) -> Result<Option<String>, Error> {
        Err(Error::OffWindows {
            path: path.to_owned(),
            access: Access::Read,
        })
    }

    /// # Errors
    ///
    /// Always, off Windows.
    pub fn write(path: &Path, _target: &str) -> Result<(), Error> {
        Err(Error::OffWindows {
            path: path.to_owned(),
            access: Access::Write,
        })
    }
}

/// Whether a shortcut whose target is `actual`, or that is missing when
/// `actual` is none, satisfies an instance asking for `target`, or for no
/// shortcut at all when `exist` is false. Targets compare ignoring case, as
/// Windows paths do.
#[must_use]
pub fn in_desired_state(exist: bool, actual: Option<&str>, target: &str) -> bool {
    match actual {
        None => !exist,
        Some(actual) => exist && actual.to_lowercase() == target.to_lowercase(),
    }
}

#[cfg(test)]
mod tests {
    use super::in_desired_state;

    const TARGET: &str = r"C:\Programs\WezTerm\wezterm-gui.exe";

    #[test]
    fn wants_a_missing_shortcut_created() {
        assert!(!in_desired_state(true, None, TARGET));
    }

    #[test]
    fn accepts_a_shortcut_to_the_target() {
        assert!(in_desired_state(true, Some(TARGET), TARGET));
    }

    #[test]
    fn ignores_case_in_the_target() {
        assert!(in_desired_state(
            true,
            Some(r"c:\programs\wezterm\WEZTERM-GUI.EXE"),
            TARGET
        ));
    }

    #[test]
    fn wants_a_shortcut_to_another_target_replaced() {
        assert!(!in_desired_state(
            true,
            Some(r"C:\Programs\Old\wezterm-gui.exe"),
            TARGET
        ));
    }

    #[test]
    fn accepts_a_missing_shortcut_when_none_is_wanted() {
        assert!(in_desired_state(false, None, TARGET));
    }

    #[test]
    fn wants_a_shortcut_removed_when_none_is_wanted() {
        assert!(!in_desired_state(false, Some(TARGET), TARGET));
    }
}
