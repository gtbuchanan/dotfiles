//! Why a `Dotfiles/PnpmGlobal` operation failed, as data, with each message
//! wording only its own part and leaving its cause to its source.

use std::env::JoinPathsError;
use std::io;

/// Why an operation failed.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The directories pnpm is searched for in couldn't be joined into a
    /// PATH.
    #[error("couldn't build PATH")]
    SearchPathUnjoinable { source: JoinPathsError },
    /// The working directory, which the search for pnpm starts from,
    /// couldn't be read.
    #[error(transparent)]
    WorkingDirectoryUnreadable { source: io::Error },
    /// No pnpm was found on the search path.
    #[error("couldn't find pnpm")]
    PnpmMissing { source: which::Error },
    /// pnpm couldn't be run.
    #[error("couldn't run pnpm")]
    PnpmUnrunnable { source: io::Error },
    /// pnpm run with `args` failed, after printing `printed` to its stderr.
    #[error("pnpm {} failed: {printed}", args.join(" "))]
    PnpmFailed { args: Vec<String>, printed: String },
    /// `pnpm ls` printed something other than its JSON listing.
    #[error("couldn't read pnpm ls output")]
    ListingUnreadable { source: serde_json::Error },
    /// `pnpm config get` printed something other than JSON.
    #[error("couldn't read pnpm config output")]
    ConfigUnreadable { source: serde_json::Error },
    /// An instance with `_exist` false gives a config or pnpmfile, which
    /// serve only installs.
    #[error("config and pnpmfile serve installs, which _exist false has none of")]
    InstallSettingsOnAbsent,
    /// An instance gives a config, but what pnpm holds wasn't read.
    #[error("globalPackagesConfig wasn't read")]
    HeldConfigUnread,
    /// An instance's package `name` has no version to pin.
    #[error("{name} has no version to pin")]
    NoVersionToPin { name: String },
    /// An instance with `_exist` false gives package `name` a version.
    #[error("{name} has a version, but _exist is false")]
    VersionOnAbsent { name: String },
    /// pnpm doesn't hold the config `set` just gave it.
    #[error("pnpm doesn't hold the globalPackagesConfig just set")]
    ConfigLeftUnset,
    /// `pnpm remove` left `names` installed.
    #[error("pnpm remove left {} installed", names.join(" "))]
    RemoveLeftInstalled { names: Vec<String> },
    /// `pnpm add` left `names` off their pinned versions.
    #[error("pnpm add left {} off its pinned version", names.join(" "))]
    AddLeftOffPin { names: Vec<String> },
}

#[cfg(test)]
mod tests {
    use super::Error;

    #[test]
    fn words_a_failed_run_with_its_arguments() {
        let error = Error::PnpmFailed {
            args: vec!["add".to_owned(), "-g".to_owned(), "tool@1.0.0".to_owned()],
            printed: "ERR_PNPM_FETCH_404".to_owned(),
        };
        assert_eq!(
            error.to_string(),
            "pnpm add -g tool@1.0.0 failed: ERR_PNPM_FETCH_404"
        );
    }

    #[test]
    fn words_a_package_with_a_version_on_an_absent_instance() {
        let error = Error::VersionOnAbsent {
            name: "tool".to_owned(),
        };
        assert_eq!(error.to_string(), "tool has a version, but _exist is false");
    }

    #[test]
    fn words_every_package_left_installed() {
        let error = Error::RemoveLeftInstalled {
            names: vec!["a".to_owned(), "b".to_owned()],
        };
        assert_eq!(error.to_string(), "pnpm remove left a b installed");
    }

    #[test]
    fn words_every_package_left_off_its_pin() {
        let error = Error::AddLeftOffPin {
            names: vec!["a".to_owned(), "b".to_owned()],
        };
        assert_eq!(
            error.to_string(),
            "pnpm add left a b off its pinned version"
        );
    }

    #[test]
    fn words_an_unreadable_working_directory_as_what_the_os_said() {
        let error = Error::WorkingDirectoryUnreadable {
            source: std::io::Error::other("deleted"),
        };
        assert_eq!(error.to_string(), "deleted");
    }

    /* Transparent, the variant hands on its cause's own source, so the
     * cause's text is rendered once. */
    #[test]
    fn leaves_an_unreadable_working_directory_without_a_further_source() {
        let error = Error::WorkingDirectoryUnreadable {
            source: std::io::Error::other("deleted"),
        };
        assert!(std::error::Error::source(&error).is_none());
    }

    #[test]
    fn words_pnpm_that_could_not_run() {
        let error = Error::PnpmUnrunnable {
            source: std::io::Error::other("denied"),
        };
        assert_eq!(error.to_string(), "couldn't run pnpm");
    }

    #[test]
    fn words_install_settings_on_an_absent_instance() {
        assert_eq!(
            Error::InstallSettingsOnAbsent.to_string(),
            "config and pnpmfile serve installs, which _exist false has none of"
        );
    }

    #[test]
    fn words_a_config_left_unset() {
        assert_eq!(
            Error::ConfigLeftUnset.to_string(),
            "pnpm doesn't hold the globalPackagesConfig just set"
        );
    }
}
