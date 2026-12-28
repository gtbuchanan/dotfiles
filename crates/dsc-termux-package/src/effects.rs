//! What the `Dotfiles.Termux/Package` resource needs from outside the
//! process. The binary implements it with `dpkg-query` and `pkg`; tests
//! replace it.

use crate::error::Error;
use crate::event::Event;

/// What the resource needs from outside the process.
pub trait Effects {
    /// What `dpkg-query` prints about `packages` in `QUERY_FORMAT`.
    ///
    /// # Errors
    ///
    /// When `dpkg-query` can't be run. One that exits nonzero, as it does
    /// when it knows none of a name, is no error: it still reports the rest.
    fn query(&self, packages: &[String]) -> Result<String, Error>;

    /// Runs pkg with `args`.
    ///
    /// # Errors
    ///
    /// When it can't be run, or fails.
    fn pkg(&self, args: &[String]) -> Result<(), Error>;

    /// Reports `event` to dsc as progress.
    fn report(&self, event: Event);
}
