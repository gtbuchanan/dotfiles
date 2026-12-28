//! Why fetching, checking, unpacking or installing a download failed, which
//! `render` words for the binaries that report it.

use std::io;
use std::path::PathBuf;
use std::string::FromUtf8Error;

/// Why a step failed.
#[derive(Debug)]
pub enum Error {
    /// The instance asks to strip components from a bare executable, which
    /// has no paths to strip.
    StripOnExecutable,
    /// The download hashes to `actual` under `algorithm`, not `expected`.
    DigestMismatch {
        algorithm: &'static str,
        actual: String,
        expected: String,
    },
    /// `tool`, curl or tar, couldn't be run.
    ToolUnrunnable {
        tool: &'static str,
        source: io::Error,
    },
    /// `tool` ran and failed, after printing `printed` to its stderr.
    ToolFailed { tool: &'static str, printed: String },
    /// curl couldn't fetch `url`, after printing `printed` to its stderr.
    FetchFailed { url: String, printed: String },
    /// The body of `url` isn't UTF-8.
    BodyNotUtf8 { url: String, source: FromUtf8Error },
    /// The downloaded file couldn't be read back to check its digest.
    DownloadUnreadable { source: io::Error },
    /// The staging directory couldn't be created.
    StagingUncreatable { source: io::Error },
    /// The downloaded executable couldn't be placed as `name`.
    ExecutableUnplaceable { name: String, source: io::Error },
    /// The staged build couldn't be swapped into the install directory.
    SwapFailed(SwapError),
}

/// Why swapping a build into its install directory failed.
#[derive(Debug)]
pub enum SwapError {
    /// A file couldn't be moved, removed or written.
    Io(io::Error),
    /// `path` already has `limit` copies set aside that are still in use.
    AsidesExhausted { path: PathBuf, limit: u32 },
}

impl From<io::Error> for SwapError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}
