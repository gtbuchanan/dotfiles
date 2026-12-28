//! What the `Dotfiles/WinGetPackage` resource needs from outside the
//! process. The binary implements it with winget and temporary files; tests
//! replace it.

use crate::error::Error;
use crate::event::Event;

/// What the resource needs from outside the process.
pub trait Effects {
    /// Tells whoever runs the resource that `event` is under way.
    fn report(&self, event: Event);

    /// What `winget export` writes for the winget source, or `None` where it
    /// fails, which leaves each package to `list`.
    fn export(&self) -> Option<String>;

    /// What `winget list` reports about `id` from `source`: its exit code,
    /// and what it printed.
    ///
    /// # Errors
    ///
    /// When winget can't be run.
    fn list(&self, id: &str, source: &str) -> Result<(Option<i32>, String), Error>;

    /// What `winget source export` prints.
    ///
    /// # Errors
    ///
    /// When winget can't be run.
    fn sources(&self) -> Result<String, Error>;

    /// Runs one `winget import` of `document`.
    ///
    /// # Errors
    ///
    /// When the document can't be written, or the import fails.
    fn import(&self, document: &str) -> Result<(), Error>;

    /// Runs winget with `args`.
    ///
    /// # Errors
    ///
    /// When winget can't be run, or fails.
    fn run(&self, args: &[String]) -> Result<(), Error>;
}
