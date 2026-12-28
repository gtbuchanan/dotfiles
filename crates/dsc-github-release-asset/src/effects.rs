//! What the `Dotfiles/GitHubReleaseAsset` resource needs from outside the
//! process. The binary implements it with curl, tar and the system clock;
//! tests replace it.

use crate::error::Error;
use crate::event::Event;
use crate::release::Asset;
use dotfiles_dsc_install::unpack::Unpack;
use std::path::Path;
use std::time::SystemTime;

/// What the resource needs from outside the process.
pub trait Effects {
    /// The releases API's JSON for `repo`'s release at `tag`.
    ///
    /// # Errors
    ///
    /// When GitHub can't be reached or doesn't answer.
    fn release(&self, repo: &str, tag: &str) -> Result<String, Error>;

    /// Downloads `asset`, checks it against its digest, unpacks it as
    /// `unpack` says, and swaps it into `path` beside `record`.
    ///
    /// # Errors
    ///
    /// When any step fails.
    fn install(
        &self,
        path: &Path,
        asset: &Asset,
        unpack: &Unpack,
        record: &str,
    ) -> Result<(), Error>;

    /// The time now.
    fn now(&self) -> SystemTime;

    /// Reports `event` to dsc.
    fn report(&self, event: Event);
}
