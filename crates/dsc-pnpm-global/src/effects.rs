//! What the `Dotfiles/PnpmGlobal` resource needs from outside the process.
//! The binary implements it by running pnpm; tests replace it.

use crate::error::Error;
use crate::event::Event;

/// What the resource needs from outside the process.
pub trait Effects {
    /// Runs pnpm with `args`, and with `home` as its `PNPM_HOME` when given.
    /// Its standard output.
    ///
    /// # Errors
    ///
    /// When pnpm can't be found or run, or fails.
    fn pnpm(&self, home: Option<&str>, args: &[String]) -> Result<String, Error>;

    /// Reports `event` to dsc as progress.
    fn report(&self, event: Event);
}
