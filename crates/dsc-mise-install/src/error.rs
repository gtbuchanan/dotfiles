//! Why a `Dotfiles/MiseInstall` operation failed, as data, with each message
//! wording only its own part and leaving its cause to its source.

use std::io;

/// Why an operation failed.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// mise couldn't be run.
    #[error("couldn't run mise")]
    MiseUnrunnable { source: io::Error },
    /// `mise ls` failed, after printing `printed` to its stderr.
    #[error("mise ls failed: {printed}")]
    ListFailed { printed: String },
    /// `mise ls` printed something other than its JSON listing.
    #[error("couldn't read mise ls's output")]
    ListingUnreadable { source: serde_json::Error },
    /// `mise install` failed, after printing `printed` to its stderr.
    #[error("mise install failed: {printed}")]
    InstallFailed { printed: String },
    /// `mise install` left `tools` missing, as `tool@version`.
    #[error("mise install left {} missing", tools.join(", "))]
    LeftMissing { tools: Vec<String> },
}

#[cfg(test)]
mod tests {
    use super::Error;

    #[test]
    fn words_mise_that_could_not_run() {
        let error = Error::MiseUnrunnable {
            source: std::io::Error::other("not found"),
        };
        assert_eq!(error.to_string(), "couldn't run mise");
    }

    #[test]
    fn words_a_listing_that_is_not_json() {
        let source = serde_json::from_str::<serde_json::Value>("mise ERROR").expect_err("not JSON");
        let error = Error::ListingUnreadable { source };
        assert_eq!(error.to_string(), "couldn't read mise ls's output");
    }

    #[test]
    fn keeps_why_a_listing_is_not_json_as_its_source() {
        let source = serde_json::from_str::<serde_json::Value>("mise ERROR").expect_err("not JSON");
        let error = Error::ListingUnreadable { source };
        assert_eq!(
            std::error::Error::source(&error).map(ToString::to_string),
            Some("expected value at line 1 column 1".to_owned())
        );
    }

    #[test]
    fn words_a_failed_install_with_what_it_printed() {
        let error = Error::InstallFailed {
            printed: "no such tool".to_owned(),
        };
        assert_eq!(error.to_string(), "mise install failed: no such tool");
    }

    #[test]
    fn words_every_pin_left_missing() {
        let error = Error::LeftMissing {
            tools: vec!["fzf@0.76.0".to_owned(), "jq@1.8.2".to_owned()],
        };
        assert_eq!(
            error.to_string(),
            "mise install left fzf@0.76.0, jq@1.8.2 missing"
        );
    }
}
