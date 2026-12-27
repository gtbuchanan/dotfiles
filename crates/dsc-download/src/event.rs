//! What the `Dotfiles/Download` resource reports while it runs, as data:
//! the binary renders it as text for dsc.

/// One step of a run worth reporting.
#[derive(Debug, PartialEq, Eq)]
pub enum Event {
    /// The download at `url` is about to be fetched and unpacked, which can
    /// take minutes.
    Downloading { url: String },
}
