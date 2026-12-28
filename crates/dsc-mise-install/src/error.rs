//! Why a `Dotfiles/MiseInstall` operation failed, which the binary words for
//! dsc.

use std::io;

/// Why an operation failed.
#[derive(Debug)]
pub enum Error {
    /// mise couldn't be run.
    MiseUnrunnable { source: io::Error },
    /// `mise ls` failed, after printing `printed` to its stderr.
    ListFailed { printed: String },
    /// `mise ls` printed something other than its JSON listing.
    ListingUnreadable { source: serde_json::Error },
    /// `mise install` failed, after printing `printed` to its stderr.
    InstallFailed { printed: String },
    /// `mise install` left `tools` missing, as `tool@version`.
    LeftMissing { tools: Vec<String> },
}
