//! Why fetching, checking, unpacking or installing a download failed, as
//! data, with each message wording only its own part and leaving its cause
//! to its source.

use std::io;
use std::path::PathBuf;
use std::string::FromUtf8Error;

/// Why a step failed.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The instance asks to strip components from a bare executable, which
    /// has no paths to strip.
    #[error("stripComponents can't apply to a bare executable")]
    StripOnExecutable,
    /// The download hashes to `actual` under `algorithm`, not `expected`.
    #[error("the download's {algorithm} is {actual}, but {expected} was expected")]
    DigestMismatch {
        algorithm: &'static str,
        actual: String,
        expected: String,
    },
    /// `tool`, curl or tar, couldn't be run.
    #[error("couldn't run {tool}")]
    ToolUnrunnable {
        tool: &'static str,
        source: io::Error,
    },
    /// `tool` ran and failed, after printing `printed` to its stderr.
    #[error("{tool} failed: {printed}")]
    ToolFailed { tool: &'static str, printed: String },
    /// curl couldn't fetch `url`, after printing `printed` to its stderr.
    #[error("couldn't fetch {url}: {printed}")]
    FetchFailed { url: String, printed: String },
    /// The body of `url` isn't UTF-8.
    #[error("{url} isn't UTF-8")]
    BodyNotUtf8 { url: String, source: FromUtf8Error },
    /// The downloaded file couldn't be read back to check its digest.
    #[error("couldn't read the download")]
    DownloadUnreadable { source: io::Error },
    /// The staging directory couldn't be created.
    #[error("couldn't stage the build")]
    StagingUncreatable { source: io::Error },
    /// The downloaded executable couldn't be placed as `name`.
    #[error("couldn't place {name}")]
    ExecutableUnplaceable { name: String, source: io::Error },
    /// The staged build couldn't be swapped into the install directory.
    #[error("couldn't install the build")]
    SwapFailed(#[source] SwapError),
}

/// Why swapping a build into its install directory failed.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum SwapError {
    /// A file couldn't be moved, removed or written.
    #[error(transparent)]
    Io(#[from] io::Error),
    /// `path` already has `limit` copies set aside that are still in use.
    #[error("{} has {limit} copies set aside and still in use", path.display())]
    AsidesExhausted { path: PathBuf, limit: u32 },
}

#[cfg(test)]
mod tests {
    use super::{Error, SwapError};
    use std::error::Error as _;
    use std::io;
    use std::path::PathBuf;

    fn denied() -> io::Error {
        io::Error::other("access denied")
    }

    #[test]
    fn words_a_tool_that_could_not_run() {
        let error = Error::ToolUnrunnable {
            tool: "tar",
            source: denied(),
        };
        assert_eq!(error.to_string(), "couldn't run tar");
    }

    #[test]
    fn words_a_failed_tool_with_what_it_printed() {
        let error = Error::ToolFailed {
            tool: "tar",
            printed: "unexpected EOF".to_owned(),
        };
        assert_eq!(error.to_string(), "tar failed: unexpected EOF");
    }

    #[test]
    fn words_a_failed_fetch() {
        let error = Error::FetchFailed {
            url: "https://example.test/sums".to_owned(),
            printed: "curl: (22) 404".to_owned(),
        };
        assert_eq!(
            error.to_string(),
            "couldn't fetch https://example.test/sums: curl: (22) 404"
        );
    }

    #[test]
    fn words_a_body_that_is_not_utf8() {
        let source = String::from_utf8(vec![0xff]).expect_err("not UTF-8");
        let error = Error::BodyNotUtf8 {
            url: "https://example.test/sums".to_owned(),
            source,
        };
        assert_eq!(error.to_string(), "https://example.test/sums isn't UTF-8");
    }

    #[test]
    fn words_a_digest_mismatch() {
        let error = Error::DigestMismatch {
            algorithm: "sha256",
            actual: "aa".to_owned(),
            expected: "bb".to_owned(),
        };
        assert_eq!(
            error.to_string(),
            "the download's sha256 is aa, but bb was expected"
        );
    }

    #[test]
    fn words_an_unreadable_download() {
        let error = Error::DownloadUnreadable { source: denied() };
        assert_eq!(error.to_string(), "couldn't read the download");
    }

    #[test]
    fn words_an_uncreatable_staging_directory() {
        let error = Error::StagingUncreatable { source: denied() };
        assert_eq!(error.to_string(), "couldn't stage the build");
    }

    #[test]
    fn words_an_unplaceable_executable() {
        let error = Error::ExecutableUnplaceable {
            name: "pkl".to_owned(),
            source: denied(),
        };
        assert_eq!(error.to_string(), "couldn't place pkl");
    }

    #[test]
    fn words_a_failed_swap() {
        let error = Error::SwapFailed(SwapError::Io(denied()));
        assert_eq!(error.to_string(), "couldn't install the build");
    }

    #[test]
    fn keeps_why_a_swap_failed_as_its_source() {
        let error = Error::SwapFailed(SwapError::AsidesExhausted {
            path: PathBuf::from("tool.exe"),
            limit: 100,
        });
        assert_eq!(
            error.source().map(ToString::to_string),
            Some("tool.exe has 100 copies set aside and still in use".to_owned())
        );
    }

    /* A swap's io error words nothing of its own, so the file system's
     * text follows "couldn't install the build" once. */
    #[test]
    fn words_a_swap_a_file_failed_as_the_file_system_did() {
        let error = SwapError::Io(denied());
        assert_eq!(error.to_string(), "access denied");
    }

    #[test]
    fn leaves_a_swap_a_file_failed_without_a_further_source() {
        assert!(SwapError::Io(denied()).source().is_none());
    }
}
