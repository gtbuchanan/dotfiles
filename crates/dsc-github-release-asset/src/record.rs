//! What an install directory records about its build, and when that record
//! settles the install without asking GitHub.

use serde::{Deserialize, Serialize};

/// What an install directory records about the build in it.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    /// The sha256 of the asset installed.
    pub digest: String,
    /// The tag it was released under.
    pub tag: String,
    /// Whether GitHub reported that release immutable.
    pub immutable: bool,
}

impl Record {
    /// The record as the install directory stores it, one line of JSON.
    ///
    /// # Errors
    ///
    /// When the record can't be serialized.
    pub fn render(&self) -> Result<String, String> {
        serde_json::to_string(self)
            .map(|json| format!("{json}\n"))
            .map_err(|error| format!("couldn't record the install: {error}"))
    }
}

/// What an install directory holds about its build.
#[derive(Debug, PartialEq, Eq)]
pub enum Installed {
    /// A record of the build.
    Recorded(Record),
    /// A bare digest, as installs made before records were kept hold.
    Legacy { digest: String },
}

impl Installed {
    /// What `text`, the install directory's record file, holds, or none when
    /// it holds nothing.
    #[must_use]
    pub fn parse(text: &str) -> Option<Installed> {
        let text = text.trim();
        if text.is_empty() {
            None
        } else if let Ok(record) = serde_json::from_str(text) {
            Some(Installed::Recorded(record))
        } else {
            Some(Installed::Legacy {
                digest: text.to_owned(),
            })
        }
    }

    /// The sha256 of the asset installed.
    #[must_use]
    pub fn digest(&self) -> &str {
        match self {
            Installed::Recorded(record) => &record.digest,
            Installed::Legacy { digest } => digest,
        }
    }
}

/// Whether `installed` is settled at `tag`: recorded from an immutable
/// release of that tag, which can't have changed since, so GitHub needn't be
/// asked.
#[must_use]
pub fn settled(installed: Option<&Installed>, tag: &str) -> bool {
    matches!(
        installed,
        Some(Installed::Recorded(record)) if record.immutable && record.tag == tag
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(tag: &str, immutable: bool) -> Installed {
        Installed::Recorded(Record {
            digest: "aa".to_owned(),
            tag: tag.to_owned(),
            immutable,
        })
    }

    #[test]
    fn renders_a_record_as_a_line_of_json() {
        let record = Record {
            digest: "aa".to_owned(),
            tag: "0.33.1".to_owned(),
            immutable: true,
        };
        assert_eq!(
            record.render(),
            Ok("{\"digest\":\"aa\",\"tag\":\"0.33.1\",\"immutable\":true}\n".to_owned())
        );
    }

    #[test]
    fn parses_a_record() {
        assert_eq!(
            Installed::parse(r#"{"digest":"aa","tag":"0.33.1","immutable":true}"#),
            Some(record("0.33.1", true))
        );
    }

    #[test]
    fn parses_a_bare_digest_as_a_legacy_install() {
        assert_eq!(
            Installed::parse("aa\n"),
            Some(Installed::Legacy {
                digest: "aa".to_owned()
            })
        );
    }

    #[test]
    fn parses_an_empty_file_as_nothing_installed() {
        assert_eq!(Installed::parse("\n"), None);
    }

    #[test]
    fn reports_a_legacy_install_s_digest() {
        let legacy = Installed::Legacy {
            digest: "aa".to_owned(),
        };
        assert_eq!(legacy.digest(), "aa");
    }

    #[test]
    fn reports_a_recorded_install_s_digest() {
        assert_eq!(record("0.33.1", true).digest(), "aa");
    }

    #[test]
    fn is_settled_at_the_immutable_tag_installed() {
        assert!(settled(Some(&record("0.33.1", true)), "0.33.1"));
    }

    #[test]
    fn is_unsettled_at_another_tag() {
        assert!(!settled(Some(&record("0.33.1", true)), "0.34.0"));
    }

    #[test]
    fn is_unsettled_for_a_mutable_release() {
        assert!(!settled(Some(&record("nightly", false)), "nightly"));
    }

    #[test]
    fn is_unsettled_for_a_legacy_install() {
        let legacy = Installed::Legacy {
            digest: "aa".to_owned(),
        };
        assert!(!settled(Some(&legacy), "0.33.1"));
    }

    #[test]
    fn is_unsettled_with_nothing_installed() {
        assert!(!settled(None, "0.33.1"));
    }
}
