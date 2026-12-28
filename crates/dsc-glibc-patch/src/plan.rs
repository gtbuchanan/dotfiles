//! What the resource decides about a binary, as pure functions of the
//! interpreter it names and the loader it should: whether it's patched, and
//! whether `grun -c` patched it.

use crate::Interpreter;
use crate::error::Error;
use std::path::Path;

/// The interpreter `named`, what the binary at `path` names, when it's
/// dynamically linked.
///
/// # Errors
///
/// When it's statically linked: it has none to patch, so an instance naming
/// one is a mistake.
pub(crate) fn dynamic(path: &Path, named: Interpreter) -> Result<String, Error> {
    match named {
        Interpreter::Dynamic(interpreter) => Ok(interpreter),
        Interpreter::Static => Err(Error::StaticallyLinked {
            path: path.to_owned(),
        }),
    }
}

/// Whether `interpreter` is glibc-runner's `loader`.
pub(crate) fn patched(interpreter: &str, loader: &Path) -> bool {
    Path::new(interpreter) == loader
}

/// Rejects the binary at `path` once `grun -c` ran on it unless it names
/// `loader` as its `interpreter`.
///
/// # Errors
///
/// When it names another.
pub(crate) fn verify(path: &Path, interpreter: &str, loader: &Path) -> Result<(), Error> {
    if patched(interpreter, loader) {
        Ok(())
    } else {
        Err(Error::Unpatched {
            path: path.to_owned(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOADER: &str = "/usr/glibc/lib/ld-linux-aarch64.so.1";

    #[test]
    fn takes_a_dynamic_binary_s_interpreter() {
        let named = Interpreter::Dynamic("/lib/ld.so".to_owned());
        assert_eq!(
            dynamic(Path::new("tool"), named),
            Ok("/lib/ld.so".to_owned())
        );
    }

    #[test]
    fn rejects_a_static_binary() {
        assert_eq!(
            dynamic(Path::new("tool"), Interpreter::Static),
            Err(Error::StaticallyLinked {
                path: "tool".into()
            })
        );
    }

    #[test]
    fn finds_a_binary_naming_the_loader_patched() {
        assert!(patched(LOADER, Path::new(LOADER)));
    }

    #[test]
    fn finds_a_binary_naming_another_interpreter_unpatched() {
        assert!(!patched("/lib/ld-linux-aarch64.so.1", Path::new(LOADER)));
    }

    #[test]
    fn accepts_a_binary_grun_left_naming_the_loader() {
        assert_eq!(verify(Path::new("tool"), LOADER, Path::new(LOADER)), Ok(()));
    }

    #[test]
    fn rejects_a_binary_grun_left_naming_another_interpreter() {
        assert_eq!(
            verify(Path::new("tool"), "/lib/ld.so", Path::new(LOADER)),
            Err(Error::Unpatched {
                path: "tool".into()
            })
        );
    }
}
