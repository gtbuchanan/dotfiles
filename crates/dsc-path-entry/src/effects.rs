//! What the `Dotfiles.Windows/PathEntry` resource needs from outside the
//! process. The binary implements it with the registry; tests replace it.

use dotfiles_win_env::{Error, Scope};

/// What the resource needs from outside the process.
pub trait Effects {
    /// The entries of the variable `name` in `scope`.
    ///
    /// # Errors
    ///
    /// When it can't be read.
    fn read(&self, scope: Scope, name: &str) -> Result<Vec<String>, Error>;

    /// Stores `entries` as the variable `name` in `scope`.
    ///
    /// # Errors
    ///
    /// When it can't be written.
    fn write(&self, scope: Scope, name: &str, entries: &[String]) -> Result<(), Error>;

    /// `entry` with its `%NAME%` variables expanded.
    fn expand(&self, entry: &str) -> String;
}
