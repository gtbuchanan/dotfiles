//! What the `Dotfiles.Termux/GlibcPatch` resource needs from outside the
//! process. The binary implements it with the environment, the machine it
//! was built for and `grun`; tests replace it.

use crate::error::Error;
use std::path::{Path, PathBuf};

/// What the resource needs from outside the process.
pub trait Effects {
    /// The Termux prefix this process runs under.
    ///
    /// # Errors
    ///
    /// When the environment doesn't say.
    fn prefix(&self) -> Result<PathBuf, Error>;

    /// The machine, as Rust's `std::env::consts::ARCH` names it.
    fn arch(&self) -> &str;

    /// Runs `grun -c` on the binary at `path`.
    ///
    /// # Errors
    ///
    /// When grun can't be run, or fails.
    fn grun(&self, path: &Path) -> Result<(), Error>;
}
