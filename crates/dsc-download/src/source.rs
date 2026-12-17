//! Where an instance's expected digest comes from, and the name its download
//! goes by.

/// Where the expected sha256 of a download comes from.
#[derive(Debug, PartialEq, Eq)]
pub enum Source {
    /// The instance gives it.
    Digest(String),
    /// A sums file at this URL publishes it.
    Sums(String),
}

/// The source an instance names with `sha256` or `checksums`.
///
/// # Errors
///
/// Unless exactly one is given.
pub fn source(sha256: Option<&str>, checksums: Option<&str>) -> Result<Source, String> {
    match (sha256, checksums) {
        (Some(digest), None) => Ok(Source::Digest(digest.to_ascii_lowercase())),
        (None, Some(url)) => Ok(Source::Sums(url.to_owned())),
        _ => Err("give either sha256 or checksums, not both".to_owned()),
    }
}

/// The file name `url` downloads, as a sums file lists it: its path's last
/// segment.
#[must_use]
pub fn file_name(url: &str) -> Option<&str> {
    let end = url.find(['?', '#']).unwrap_or(url.len());
    url[..end]
        .rsplit('/')
        .next()
        .filter(|name| !name.is_empty())
}

#[cfg(test)]
mod tests {
    use super::{Source, file_name, source};

    #[test]
    fn takes_a_given_digest() {
        assert_eq!(
            source(Some("aa11"), None),
            Ok(Source::Digest("aa11".to_owned()))
        );
    }

    #[test]
    fn lowercases_a_given_digest() {
        assert_eq!(
            source(Some("AA11"), None),
            Ok(Source::Digest("aa11".to_owned()))
        );
    }

    #[test]
    fn takes_a_sums_file() {
        assert_eq!(
            source(None, Some("https://example.com/sums")),
            Ok(Source::Sums("https://example.com/sums".to_owned()))
        );
    }

    #[test]
    fn rejects_both_sources() {
        assert!(source(Some("aa11"), Some("https://example.com/sums")).is_err());
    }

    #[test]
    fn rejects_neither_source() {
        assert!(source(None, None).is_err());
    }

    #[test]
    fn names_the_download_by_its_last_path_segment() {
        assert_eq!(
            file_name("https://gitea.com/gitea/cli/releases/download/v1/gt-linux-arm64"),
            Some("gt-linux-arm64")
        );
    }

    #[test]
    fn leaves_the_query_out_of_the_name() {
        assert_eq!(
            file_name("https://example.com/a/gt.tar.gz?raw=1"),
            Some("gt.tar.gz")
        );
    }

    #[test]
    fn leaves_the_fragment_out_of_the_name() {
        assert_eq!(
            file_name("https://example.com/a/gt.tar.gz#top"),
            Some("gt.tar.gz")
        );
    }

    #[test]
    fn finds_no_name_in_a_url_ending_in_a_slash() {
        assert_eq!(file_name("https://example.com/a/"), None);
    }
}
