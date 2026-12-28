//! The install steps' errors worded for dsc, which quotes them to whoever
//! ran the configuration. Kept apart from the steps, which report only data,
//! for every binary that installs a download.

use crate::error::{Error, SwapError};

/// `error` worded for dsc.
#[must_use]
pub fn render_error(error: &Error) -> String {
    match error {
        Error::StripOnExecutable => "stripComponents can't apply to a bare executable".to_owned(),
        Error::DigestMismatch {
            algorithm,
            actual,
            expected,
        } => format!("the download's {algorithm} is {actual}, but {expected} was expected"),
        Error::ToolUnrunnable { tool, source } => format!("couldn't run {tool}: {source}"),
        Error::ToolFailed { tool, printed } => format!("{tool} failed: {printed}"),
        Error::FetchFailed { url, printed } => format!("couldn't fetch {url}: {printed}"),
        Error::BodyNotUtf8 { url, source } => format!("{url} isn't UTF-8: {source}"),
        Error::DownloadUnreadable { source } => format!("couldn't read the download: {source}"),
        Error::StagingUncreatable { source } => format!("couldn't stage the build: {source}"),
        Error::ExecutableUnplaceable { name, source } => format!("couldn't place {name}: {source}"),
        Error::SwapFailed(error) => format!("couldn't install the build: {}", swap_error(error)),
    }
}

fn swap_error(error: &SwapError) -> String {
    match error {
        SwapError::Io(source) => source.to_string(),
        SwapError::AsidesExhausted { path, limit } => format!(
            "{} has {limit} copies set aside and still in use",
            path.display()
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::render_error;
    use crate::error::{Error, SwapError};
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
        assert_eq!(render_error(&error), "couldn't run tar: access denied");
    }

    #[test]
    fn words_a_failed_fetch() {
        let error = Error::FetchFailed {
            url: "https://example.test/sums".to_owned(),
            printed: "curl: (22) 404".to_owned(),
        };
        assert_eq!(
            render_error(&error),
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
        assert_eq!(
            render_error(&error),
            "https://example.test/sums isn't UTF-8: invalid utf-8 sequence of 1 bytes from index 0"
        );
    }

    #[test]
    fn words_an_unreadable_download() {
        let error = Error::DownloadUnreadable { source: denied() };
        assert_eq!(
            render_error(&error),
            "couldn't read the download: access denied"
        );
    }

    #[test]
    fn words_an_uncreatable_staging_directory() {
        let error = Error::StagingUncreatable { source: denied() };
        assert_eq!(
            render_error(&error),
            "couldn't stage the build: access denied"
        );
    }

    #[test]
    fn words_an_unplaceable_executable() {
        let error = Error::ExecutableUnplaceable {
            name: "pkl".to_owned(),
            source: denied(),
        };
        assert_eq!(render_error(&error), "couldn't place pkl: access denied");
    }

    #[test]
    fn words_a_swap_a_file_failed() {
        let error = Error::SwapFailed(SwapError::Io(denied()));
        assert_eq!(
            render_error(&error),
            "couldn't install the build: access denied"
        );
    }

    #[test]
    fn words_a_file_with_every_aside_in_use() {
        let error = Error::SwapFailed(SwapError::AsidesExhausted {
            path: PathBuf::from("tool.exe"),
            limit: 100,
        });
        assert_eq!(
            render_error(&error),
            "couldn't install the build: tool.exe has 100 copies set aside and still in use"
        );
    }
}
