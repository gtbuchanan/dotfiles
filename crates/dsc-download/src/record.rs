//! What an install directory records about its download, and when that record
//! settles the install.

use crate::error::Error;
use dotfiles_dsc_install::swap;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// The file in an install directory that records the download in it.
pub const STAMP: &str = ".download";

/// What `dir` records about the download installed in it, or none when it
/// holds no record.
#[must_use]
pub fn read(dir: &Path) -> Option<Record> {
    swap::installed(dir, STAMP).and_then(|text| Record::parse(&text))
}

/// What an install directory records about the download in it.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    /// The URL it was downloaded from.
    pub url: String,
    /// Its sha256.
    pub digest: String,
}

impl Record {
    /// The record as the install directory stores it, one line of JSON.
    ///
    /// # Errors
    ///
    /// When the record can't be serialized.
    pub fn render(&self) -> Result<String, Error> {
        serde_json::to_string(self)
            .map(|json| format!("{json}\n"))
            .map_err(|source| Error::RecordUnserializable { source })
    }

    /// The record `text` holds, or none when it holds no record.
    #[must_use]
    pub fn parse(text: &str) -> Option<Record> {
        serde_json::from_str(text.trim()).ok()
    }
}

/// Whether the install matches the instance: present and downloaded from
/// `url`, matching `sha256` when the instance gives one, or absent when it
/// shouldn't `exist`.
#[must_use]
pub fn in_desired_state(
    exist: bool,
    installed: Option<&Record>,
    url: &str,
    sha256: Option<&str>,
) -> bool {
    match installed {
        None => !exist,
        Some(record) => {
            exist && record.url == url && sha256.is_none_or(|digest| record.digest == digest)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Record, in_desired_state};

    const URL: &str = "https://example.com/v1/gt";

    fn record(url: &str, digest: &str) -> Record {
        Record {
            url: url.to_owned(),
            digest: digest.to_owned(),
        }
    }

    #[test]
    fn reads_back_a_rendered_record() {
        let rendered = record(URL, "aa11").render().expect("rendered");
        assert_eq!(Record::parse(&rendered), Some(record(URL, "aa11")));
    }

    #[test]
    fn renders_one_line() {
        let rendered = record(URL, "aa11").render().expect("rendered");
        assert_eq!(rendered.lines().count(), 1);
    }

    #[test]
    fn reads_no_record_from_other_text() {
        assert_eq!(Record::parse("aa11"), None);
    }

    #[test]
    fn settles_an_install_from_the_same_url() {
        assert!(in_desired_state(
            true,
            Some(&record(URL, "aa11")),
            URL,
            None
        ));
    }

    #[test]
    fn unsettles_an_install_from_another_url() {
        let old = record("https://example.com/v0/gt", "aa11");
        assert!(!in_desired_state(true, Some(&old), URL, None));
    }

    #[test]
    fn unsettles_an_install_whose_digest_the_instance_contradicts() {
        assert!(!in_desired_state(
            true,
            Some(&record(URL, "aa11")),
            URL,
            Some("bb22")
        ));
    }

    #[test]
    fn settles_an_install_whose_digest_the_instance_matches() {
        assert!(in_desired_state(
            true,
            Some(&record(URL, "aa11")),
            URL,
            Some("aa11")
        ));
    }

    #[test]
    fn unsettles_a_missing_install() {
        assert!(!in_desired_state(true, None, URL, None));
    }

    #[test]
    fn settles_an_absent_install_that_shouldn_t_exist() {
        assert!(in_desired_state(false, None, URL, None));
    }

    #[test]
    fn unsettles_an_install_that_shouldn_t_exist() {
        assert!(!in_desired_state(
            false,
            Some(&record(URL, "aa11")),
            URL,
            None
        ));
    }
}
