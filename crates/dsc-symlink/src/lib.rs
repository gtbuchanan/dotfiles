//! The decisions behind the `Dotfiles/Symlink` DSC resource, which owns one
//! symbolic link, and the filesystem calls that carry them out.

use std::path::{Path, PathBuf};

/// What sits at a link's path now.
#[derive(Debug, PartialEq, Eq)]
pub enum Found {
    /// Nothing.
    Missing,
    /// A symbolic link, holding this target as stored.
    Symlink(PathBuf),
    /// A file or directory that isn't a symbolic link.
    Other,
}

/// Whether what was `found` at a link's path satisfies an instance asking
/// for a link to `target`, or for no link when `exist` is false. Targets
/// compare as stored, unresolved, the way `ln -s` writes them.
#[must_use]
pub fn in_desired_state(exist: bool, found: &Found, target: &Path) -> bool {
    match found {
        Found::Symlink(actual) => exist && actual == target,
        Found::Missing | Found::Other => !exist,
    }
}

#[cfg(unix)]
pub mod link;

/// Symbolic links are managed on Unix alone; elsewhere every call fails.
#[cfg(not(unix))]
pub mod link {
    use super::Found;
    use std::path::Path;

    /// # Errors
    ///
    /// Always, off Unix.
    pub fn find(path: &Path) -> Result<Found, String> {
        Err(format!(
            "can't read {}: dsc-symlink manages Unix links only",
            path.display()
        ))
    }

    /// # Errors
    ///
    /// Always, off Unix.
    pub fn create(path: &Path, _target: &Path) -> Result<(), String> {
        Err(format!(
            "can't write {}: dsc-symlink manages Unix links only",
            path.display()
        ))
    }

    /// # Errors
    ///
    /// Always, off Unix.
    pub fn remove(path: &Path) -> Result<(), String> {
        Err(format!(
            "can't remove {}: dsc-symlink manages Unix links only",
            path.display()
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::{Found, in_desired_state};
    use std::path::{Path, PathBuf};

    const TARGET: &str = "/home/user/.ssh/start_agent.sh";

    #[test]
    fn wants_a_missing_link_created() {
        assert!(!in_desired_state(true, &Found::Missing, Path::new(TARGET)));
    }

    #[test]
    fn accepts_a_link_to_the_target() {
        assert!(in_desired_state(
            true,
            &Found::Symlink(PathBuf::from(TARGET)),
            Path::new(TARGET)
        ));
    }

    #[test]
    fn wants_a_link_to_another_target_replaced() {
        assert!(!in_desired_state(
            true,
            &Found::Symlink(PathBuf::from("/elsewhere/start_agent.sh")),
            Path::new(TARGET)
        ));
    }

    #[test]
    fn wants_a_file_in_the_way_replaced() {
        assert!(!in_desired_state(true, &Found::Other, Path::new(TARGET)));
    }

    #[test]
    fn accepts_a_missing_link_when_none_is_wanted() {
        assert!(in_desired_state(false, &Found::Missing, Path::new(TARGET)));
    }

    #[test]
    fn wants_a_link_removed_when_none_is_wanted() {
        assert!(!in_desired_state(
            false,
            &Found::Symlink(PathBuf::from(TARGET)),
            Path::new(TARGET)
        ));
    }

    #[test]
    fn accepts_a_file_that_is_no_link_when_none_is_wanted() {
        assert!(in_desired_state(false, &Found::Other, Path::new(TARGET)));
    }
}
