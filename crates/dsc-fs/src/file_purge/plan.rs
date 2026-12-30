//! What `set` makes of each deletion it attempts.

use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

/// What came of deleting one matching file.
#[derive(Debug)]
pub(crate) enum Removal {
    Removed,
    /// The system refused permission to delete the file at the path, which
    /// `set` reports and skips: failing would fail every apply until
    /// someone fixed the permissions.
    Refused(PathBuf),
    /// Anything else, which fails `set`; the files before it stay deleted.
    Failed(io::Error),
}

/// What `result`, the outcome of deleting `path`, means for `set`.
pub(crate) fn removal(path: &Path, result: io::Result<()>) -> Removal {
    match result {
        Ok(()) => Removal::Removed,
        Err(error) if error.kind() == ErrorKind::PermissionDenied => {
            Removal::Refused(path.to_owned())
        }
        Err(error) => Removal::Failed(error),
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
        assert!(matches!(removal(&link(), Ok(())), Removal::Removed));
    }

    #[test]
    fn reads_a_permission_refusal_as_refused() {
        assert!(matches!(
            removal(&link(), Err(io::Error::from(ErrorKind::PermissionDenied))),
            Removal::Refused(path) if path == link()
        ));
    }

    #[test]
    fn reads_any_other_error_as_a_failure() {
        assert!(matches!(
            removal(&link(), Err(io::Error::other("disk gone"))),
            Removal::Failed(error) if error.to_string() == "disk gone"
        ));
    }
}
