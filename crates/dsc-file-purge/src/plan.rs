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
