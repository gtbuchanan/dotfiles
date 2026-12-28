//! Why a `Dotfiles/Download` operation failed, as data, with each message
//! wording only its own part and leaving its cause to its source.

use std::io;

/// Why an operation failed.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The instance gives both `sha256` and `checksums`, or neither.
    #[error("give either sha256 or checksums, not both")]
    NotExactlyOneSource,
    /// The download's `url` has no file name to look up in a sums file.
    #[error("{url} names no file to look up")]
    NoFileName { url: String },
    /// The sums file at `checksums` wasn't fetched before it was needed.
    #[error("{checksums} wasn't fetched")]
    SumsUnfetched { checksums: String },
    /// The sums file at `checksums` publishes no sha256 for `name`.
    #[error("{checksums} publishes no sha256 for {name}")]
    NoSha256 { checksums: String, name: String },
    /// The record of the install couldn't be serialized.
    #[error("couldn't record the install")]
    RecordUnserializable { source: serde_json::Error },
    /// The unwanted install couldn't be removed.
    #[error("couldn't remove the install")]
    InstallUndeletable { source: io::Error },
    /// A step the install library takes failed: fetching, checking,
    /// unpacking or swapping in the download.
    #[error(transparent)]
    InstallStep(dotfiles_dsc_install::error::Error),
}

#[cfg(test)]
mod tests {
    use super::Error;
    use std::io;

    #[test]
    fn words_sums_that_were_not_fetched() {
        let error = Error::SumsUnfetched {
            checksums: "https://example.test/sums".to_owned(),
        };
        assert_eq!(
            error.to_string(),
            "https://example.test/sums wasn't fetched"
        );
    }

    #[test]
    fn words_an_undeletable_install() {
        let error = Error::InstallUndeletable {
            source: io::Error::other("access denied"),
        };
        assert_eq!(error.to_string(), "couldn't remove the install");
    }

    #[test]
    fn words_sums_without_the_file() {
        let error = Error::NoSha256 {
            checksums: "https://example.test/sums".to_owned(),
            name: "tool.tar.gz".to_owned(),
        };
        assert_eq!(
            error.to_string(),
            "https://example.test/sums publishes no sha256 for tool.tar.gz"
        );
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
