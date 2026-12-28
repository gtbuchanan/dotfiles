//! What the `Dotfiles/GitHubReleaseAsset` resource reports while it runs, as
//! data: the binary renders it as text for dsc.

use crate::error::Error;

/// Something about a run worth reporting.
#[derive(Debug)]
pub enum Event {
    /// `repo`'s `asset` at `tag` is about to be fetched and unpacked, which
    /// can take minutes.
    Downloading {
        repo: String,
        tag: String,
        asset: String,
    },
    /// GitHub couldn't be asked about the release, so the run goes on with
    /// what's installed.
    Unreachable { error: Error },
}
