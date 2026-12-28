//! What the `Dotfiles/MiseInstall` resource needs from outside the process.
//! The binary implements it with `mise` run from the home directory; tests
//! replace it.

use crate::error::Error;
use crate::event::Event;

/// What the resource needs from outside the process.
pub trait Effects {
    /// What `mise ls --missing --json` prints.
    ///
    /// # Errors
    ///
    /// When mise can't be run, or fails.
    fn list(&self) -> Result<String, Error>;

    /// Runs `mise install`.
    ///
    /// # Errors
    ///
    /// When mise can't be run, or fails.
    fn install(&self) -> Result<(), Error>;

    /// Reports `event` to dsc as progress.
    fn report(&self, event: Event);
}
