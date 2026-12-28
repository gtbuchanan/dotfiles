//! What the `Dotfiles/VSCodeExtension` resource needs from outside the
//! process. The binary implements it with `code` as PATH finds it; tests
//! replace it.

use crate::error::Error;
use crate::event::Event;

/// What the resource needs from outside the process.
pub trait Effects {
    /// Tells whoever runs the resource that `event` is under way.
    fn report(&self, event: Event);

    /// What `code --list-extensions` prints, or `None` where VS Code isn't
    /// on PATH.
    ///
    /// # Errors
    ///
    /// When `code` can't be run, or fails.
    fn list(&self) -> Result<Option<String>, Error>;

    /// Runs `code` with `args`.
    ///
    /// # Errors
    ///
    /// When `code` isn't on PATH, can't be run, or fails.
    fn code(&self, args: &[String]) -> Result<(), Error>;
}
