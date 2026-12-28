//! What the `Dotfiles.Windows/VSComponents` resource needs from outside the
//! process. The binary implements it with the Visual Studio installer's own
//! programs and dsc's trace lines; tests replace it.

use crate::error::Error;
use crate::event::Event;

/// What one run of the installer left behind: its exit code, and what it
/// printed to stdout and stderr.
pub type Ran = (Option<i32>, String, String);

/// What the resource needs from outside the process.
pub trait Effects {
    /// What `vswhere` prints about every installation, as JSON.
    ///
    /// # Errors
    ///
    /// When vswhere can't be found or run, or fails.
    fn vswhere(&self) -> Result<String, Error>;

    /// Runs the installer, `setup`, with `args`.
    ///
    /// # Errors
    ///
    /// When it can't be found or run. One that runs and fails is no error
    /// here: what its exit code means is `crate::modified`'s to judge.
    fn setup(&self, args: &[String]) -> Result<Ran, Error>;

    /// Tells whoever runs the resource that `event` is under way.
    fn report(&self, event: Event);
}
