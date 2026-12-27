//! What the `Dotfiles/GitHubReleaseAsset` resource reports while it runs, as
//! data: the binary renders it as text for dsc.

/// One step of a run worth reporting.
#[derive(Debug, PartialEq, Eq)]
pub enum Event {
    /// `repo`'s `asset` at `tag` is about to be fetched and unpacked, which
    /// can take minutes.
    Downloading {
        repo: String,
        tag: String,
        asset: String,
    },
}
