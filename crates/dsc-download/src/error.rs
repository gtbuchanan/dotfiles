//! Why a `Dotfiles/Download` operation failed, which the binary words for
//! dsc.

use std::io;

/// Why an operation failed.
#[derive(Debug)]
pub enum Error {
    /// The instance gives both `sha256` and `checksums`, or neither.
    NotExactlyOneSource,
    /// The download's `url` has no file name to look up in a sums file.
    NoFileName { url: String },
    /// The sums file at `checksums` wasn't fetched before it was needed.
    SumsUnfetched { checksums: String },
    /// The sums file at `checksums` publishes no sha256 for `name`.
    NoSha256 { checksums: String, name: String },
    /// The record of the install couldn't be serialized.
    RecordUnserializable { source: serde_json::Error },
    /// The unwanted install couldn't be removed.
    InstallUndeletable { source: io::Error },
    /// A step the install library takes failed: fetching, checking,
    /// unpacking or swapping in the download.
    InstallStep(dotfiles_dsc_install::error::Error),
}
