//! Why a `Dotfiles/GitHubReleaseAsset` operation failed, which the binary
//! words for dsc.

use std::io;

/// Why an operation failed.
#[derive(Debug)]
pub enum Error {
    /// The instance's `checkEvery`, `every`, isn't a duration.
    CheckEveryNotDuration {
        every: String,
        source: humantime::DurationError,
    },
    /// GitHub couldn't be asked about the release, and the desired build
    /// isn't installed to fall back on.
    GitHubUnreachableUninstalled,
    /// GitHub's answer isn't a release.
    ReleaseUnreadable { source: serde_json::Error },
    /// The instance requires an immutable release, and GitHub doesn't
    /// report this one as such, so its asset `name` could be replaced.
    ReleaseNotImmutable { name: String },
    /// The release has no asset named `name`.
    NoAsset { name: String },
    /// GitHub reports no sha256 for the asset `name`.
    NoSha256 { name: String },
    /// GitHub serves a build with the sha256 `served`, not the `pinned` one.
    PinMismatch { served: String, pinned: String },
    /// The record of the install couldn't be serialized.
    RecordUnserializable { source: serde_json::Error },
    /// The record of the install couldn't be written.
    RecordUnwritable { source: io::Error },
    /// The unwanted install couldn't be removed.
    InstallUndeletable { source: io::Error },
    /// `repo`'s release at `tag` couldn't be fetched.
    ReleaseUnfetchable {
        repo: String,
        tag: String,
        source: dotfiles_dsc_install::error::Error,
    },
    /// A step the install library takes failed: fetching, checking,
    /// unpacking or swapping in the asset.
    InstallStep(dotfiles_dsc_install::error::Error),
}
