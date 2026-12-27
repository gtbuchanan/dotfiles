//! What `set` makes of each deletion it attempts.

use std::io::{self, ErrorKind};
use std::path::Path;

/// What came of deleting one matching file.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Removal {
    Removed,
    /// The system refused permission, which `set` warns about and skips:
    /// failing would fail every apply until someone fixed the permissions.
    Refused(String),
    /// Anything else, which fails `set`; the files before it stay deleted.
    Failed(String),
}

/// What `result`, the outcome of deleting `path`, means for `set`.
pub(crate) fn removal(path: &Path, result: io::Result<()>) -> Removal {
    match result {
        Ok(()) => Removal::Removed,
        Err(error) if error.kind() == ErrorKind::PermissionDenied => {
            Removal::Refused(format!("not allowed to delete {}", path.display()))
        }
        Err(error) => Removal::Failed(format!("couldn't delete {}: {error}", path.display())),
    }
}

#[cfg(test)]
mod tests {
    use super::{Removal, removal};
    use std::io::{self, ErrorKind};
    use std::path::{Path, PathBuf};

    fn link() -> PathBuf {
        Path::new("desktop").join("a.lnk")
    }

    #[test]
    fn reads_a_deletion_that_succeeded_as_removed() {
        assert_eq!(removal(&link(), Ok(())), Removal::Removed);
    }

    #[test]
    fn reads_a_permission_refusal_as_a_warning() {
        assert_eq!(
            removal(&link(), Err(io::Error::from(ErrorKind::PermissionDenied))),
            Removal::Refused(format!("not allowed to delete {}", link().display()))
        );
    }

    #[test]
    fn reads_any_other_error_as_a_failure_naming_the_file() {
        assert_eq!(
            removal(&link(), Err(io::Error::other("disk gone"))),
            Removal::Failed(format!("couldn't delete {}: disk gone", link().display()))
        );
    }
}
