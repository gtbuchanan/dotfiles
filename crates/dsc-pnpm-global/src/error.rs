//! Why a `Dotfiles/PnpmGlobal` operation failed, which the binary words for
//! dsc.

use std::env::JoinPathsError;
use std::io;

/// Why an operation failed.
#[derive(Debug)]
pub enum Error {
    /// The directories pnpm is searched for in couldn't be joined into a
    /// PATH.
    SearchPathUnjoinable { source: JoinPathsError },
    /// The working directory, which the search for pnpm starts from,
    /// couldn't be read.
    WorkingDirectoryUnreadable { source: io::Error },
    /// No pnpm was found on the search path.
    PnpmMissing { source: which::Error },
    /// pnpm couldn't be run.
    PnpmUnrunnable { source: io::Error },
    /// pnpm run with `args` failed, after printing `printed` to its stderr.
    PnpmFailed { args: Vec<String>, printed: String },
    /// `pnpm ls` printed something other than its JSON listing.
    ListingUnreadable { source: serde_json::Error },
    /// `pnpm config get` printed something other than JSON.
    ConfigUnreadable { source: serde_json::Error },
    /// An instance with `_exist` false gives a config or pnpmfile, which
    /// serve only installs.
    InstallSettingsOnAbsent,
    /// An instance gives a config, but what pnpm holds wasn't read.
    HeldConfigUnread,
    /// An instance's package `name` has no version to pin.
    NoVersionToPin { name: String },
    /// An instance with `_exist` false gives package `name` a version.
    VersionOnAbsent { name: String },
    /// pnpm doesn't hold the config `set` just gave it.
    ConfigLeftUnset,
    /// `pnpm remove` left `names` installed.
    RemoveLeftInstalled { names: Vec<String> },
    /// `pnpm add` left `names` off their pinned versions.
    AddLeftOffPin { names: Vec<String> },
}
