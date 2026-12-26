//! What the resource decides about a binary, as pure functions of the
//! interpreter it names and the loader it should: whether it's patched, and
//! whether `grun -c` patched it.

use crate::Interpreter;
use std::path::Path;

/// The interpreter `named`, what the binary at `path` names, when it's
/// dynamically linked.
///
/// # Errors
///
/// When it's statically linked: it has none to patch, so an instance naming
/// one is a mistake.
pub(crate) fn dynamic(path: &Path, named: Interpreter) -> Result<String, String> {
    match named {
        Interpreter::Dynamic(interpreter) => Ok(interpreter),
        Interpreter::Static => Err(format!(
            "{} is statically linked, with no interpreter to patch",
            path.display()
        )),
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
pub(crate) fn verify(path: &Path, interpreter: &str, loader: &Path) -> Result<(), String> {
    if patched(interpreter, loader) {
        Ok(())
    } else {
        Err(format!(
            "grun -c left {} naming another interpreter",
            path.display()
        ))
    }
}
