//! What the `Dotfiles/Download` resource needs from outside the process. The
//! binary implements it with curl and tar; tests replace it.

use crate::error::Error;
use crate::event::Event;
use dotfiles_dsc_install::unpack::Unpack;
use std::path::Path;

/// What the resource needs from outside the process.
pub trait Effects {
    /// The text of the sums file at `url`.
    ///
    /// # Errors
    ///
    /// When it can't be fetched.
    fn sums(&self, url: &str) -> Result<String, Error>;

    /// Downloads `url`, checks it against the sha256 `digest`, unpacks it as
    /// `unpack` says, and swaps it into `path` beside `record`.
    ///
    /// # Errors
    ///
    /// When any step fails.
    fn install(
        &self,
        path: &Path,
        url: &str,
        digest: &str,
        unpack: &Unpack,
        record: &str,
    ) -> Result<(), Error>;

    /// Reports `event` to dsc as progress.
    fn report(&self, event: Event);
}
