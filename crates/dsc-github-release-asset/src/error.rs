//! Why a `Dotfiles/GitHubReleaseAsset` operation failed, as data, with each
//! message wording only its own part and leaving its cause to its source.

use std::io;

/// Why an operation failed.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The instance's `checkEvery`, `every`, isn't a duration.
    #[error("checkEvery {every:?} isn't a duration")]
    CheckEveryNotDuration {
        every: String,
        source: humantime::DurationError,
    },
    /// GitHub couldn't be asked about the release, and the desired build
    /// isn't installed to fall back on.
    #[error("GitHub can't be reached, and the desired build isn't installed")]
    GitHubUnreachableUninstalled,
    /// GitHub's answer isn't a release.
    #[error("couldn't read the release")]
    ReleaseUnreadable { source: serde_json::Error },
    /// The instance requires an immutable release, and GitHub doesn't
    /// report this one as such, so its asset `name` could be replaced.
    #[error("GitHub doesn't report the release as immutable, so its {name} could be replaced")]
    ReleaseNotImmutable { name: String },
    /// The release has no asset named `name`.
    #[error("the release has no asset named {name}")]
    NoAsset { name: String },
    /// GitHub reports no sha256 for the asset `name`.
    #[error("GitHub reports no sha256 for {name}")]
    NoSha256 { name: String },
    /// GitHub serves a build with the sha256 `served`, not the `pinned` one.
    #[error("GitHub serves a build with sha256 {served}, not the pinned {pinned}")]
    PinMismatch { served: String, pinned: String },
    /// The record of the install couldn't be serialized.
    #[error("couldn't record the install")]
    RecordUnserializable { source: serde_json::Error },
    /// The record of the install couldn't be written.
    #[error("couldn't record the install")]
    RecordUnwritable { source: io::Error },
    /// The unwanted install couldn't be removed.
    #[error("couldn't remove the install")]
    InstallUndeletable { source: io::Error },
    /// `repo`'s release at `tag` couldn't be fetched.
    #[error("couldn't fetch {repo}'s {tag} release")]
    ReleaseUnfetchable {
        repo: String,
        tag: String,
        source: dotfiles_dsc_install::error::Error,
    },
    /// A step the install library takes failed: fetching, checking,
    /// unpacking or swapping in the asset.
    #[error(transparent)]
    InstallStep(dotfiles_dsc_install::error::Error),
}

#[cfg(test)]
mod tests {
    use super::Error;
    use std::io;

    #[test]
    fn words_a_release_that_is_not_json() {
        let source = serde_json::from_str::<serde_json::Value>("{").expect_err("not JSON");
        let error = Error::ReleaseUnreadable { source };
        assert_eq!(error.to_string(), "couldn't read the release");
    }

    #[test]
    fn words_a_release_github_does_not_report_immutable() {
        let error = Error::ReleaseNotImmutable {
            name: "tool.tar.gz".to_owned(),
        };
        assert_eq!(
            error.to_string(),
            "GitHub doesn't report the release as immutable, so its tool.tar.gz could be replaced"
        );
    }

    #[test]
    fn words_an_asset_without_a_sha256() {
        let error = Error::NoSha256 {
            name: "tool.tar.gz".to_owned(),
        };
        assert_eq!(
            error.to_string(),
            "GitHub reports no sha256 for tool.tar.gz"
        );
    }

    #[test]
    fn words_an_unwritable_record() {
        let error = Error::RecordUnwritable {
            source: io::Error::other("access denied"),
        };
        assert_eq!(error.to_string(), "couldn't record the install");
    }

    #[test]
    fn words_an_undeletable_install() {
        let error = Error::InstallUndeletable {
            source: io::Error::other("access denied"),
        };
        assert_eq!(error.to_string(), "couldn't remove the install");
    }

    #[test]
    fn words_a_check_interval_that_is_not_a_duration() {
        let source = humantime::parse_duration("soon").expect_err("not a duration");
        let error = Error::CheckEveryNotDuration {
            every: "soon".to_owned(),
            source,
        };
        assert_eq!(error.to_string(), "checkEvery \"soon\" isn't a duration");
    }

    #[test]
    fn words_an_unreachable_github_without_an_install() {
        assert_eq!(
            Error::GitHubUnreachableUninstalled.to_string(),
            "GitHub can't be reached, and the desired build isn't installed"
        );
    }

    #[test]
    fn words_a_release_it_could_not_fetch() {
        let error = Error::ReleaseUnfetchable {
            repo: "owner/tool".to_owned(),
            tag: "v1".to_owned(),
            source: dotfiles_dsc_install::error::Error::StripOnExecutable,
        };
        assert_eq!(error.to_string(), "couldn't fetch owner/tool's v1 release");
    }

    /* The install step words itself, so it reads here as it does there. */
    #[test]
    fn words_a_failed_install_step_as_the_step_does() {
        let error = Error::InstallStep(dotfiles_dsc_install::error::Error::StripOnExecutable);
        assert_eq!(
            error.to_string(),
            "stripComponents can't apply to a bare executable"
        );
    }
}
