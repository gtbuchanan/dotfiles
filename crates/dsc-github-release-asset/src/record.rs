//! What an install directory records about its build, and when that record
//! settles the install without asking GitHub.

use crate::error::Error;
use dotfiles_dsc_install::swap;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime};

/// The file in an install directory that records the build installed in it.
pub const STAMP: &str = ".github-release-asset";

/// What `dir` records about the build installed in it, or none when it holds
/// no record.
#[must_use]
pub fn read(dir: &Path) -> Option<Record> {
    swap::installed(dir, STAMP).and_then(|text| Record::parse(&text))
}

/// Stores `record` in `dir`, in place of what it recorded before.
///
/// # Errors
///
/// When the record can't be serialized or written.
pub fn write(dir: &Path, record: &Record) -> Result<(), Error> {
    fs::write(dir.join(STAMP), record.render()?)
        .map_err(|source| Error::RecordUnwritable { source })
}

/// What an install directory records about the build in it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    /// The sha256 of the asset installed.
    pub digest: String,
    /// The tag it was released under.
    pub tag: String,
    /// Whether GitHub reported that release immutable.
    pub immutable: bool,
    /// When GitHub last confirmed the build, in seconds since the Unix epoch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checked: Option<u64>,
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

    /// The record `text`, the install directory's record file, holds, or none
    /// when it holds no record.
    #[must_use]
    pub fn parse(text: &str) -> Option<Record> {
        serde_json::from_str(text.trim()).ok()
    }

    /// This record, confirmed by GitHub at `now`. A `now` before the Unix
    /// epoch records no check.
    #[must_use]
    pub fn checked_at(self, now: SystemTime) -> Record {
        let checked = now
            .duration_since(SystemTime::UNIX_EPOCH)
            .ok()
            .map(|since| since.as_secs());
        Record { checked, ..self }
    }
}

/// Whether `installed` is settled at `tag` as of `now`, so GitHub needn't be
/// asked. With a `pinned` digest, it is when it's that build. Without one,
/// when it's recorded from an immutable release of that tag, which can't
/// have changed since, or confirmed by GitHub less than `check_every` ago.
#[must_use]
pub fn settled(
    installed: Option<&Record>,
    tag: &str,
    now: SystemTime,
    check_every: Option<Duration>,
    pinned: Option<&str>,
) -> bool {
    let Some(record) = installed else {
        return false;
    };
    record.tag == tag
        && match pinned {
            Some(pinned) => record.digest.eq_ignore_ascii_case(pinned),
            None => record.immutable || recently_checked(record, now, check_every),
        }
}

/// Whether GitHub confirmed `record` less than `check_every` before `now`. A
/// check recorded after `now` counts as stale, so a clock set back can't
/// stretch the cache.
fn recently_checked(record: &Record, now: SystemTime, check_every: Option<Duration>) -> bool {
    let (Some(checked), Some(check_every)) = (record.checked, check_every) else {
        return false;
    };
    let checked = SystemTime::UNIX_EPOCH + Duration::from_secs(checked);
    now.duration_since(checked)
        .is_ok_and(|age| age < check_every)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_back_the_record_it_wrote() {
        let dir = tempfile::tempdir().expect("a temp directory");
        let written = record("0.33.1", true);
        write(dir.path(), &written).expect("the record written");
        assert_eq!(read(dir.path()), Some(written));
    }

    #[test]
    fn reads_no_record_from_a_directory_without_one() {
        let dir = tempfile::tempdir().expect("a temp directory");
        assert_eq!(read(dir.path()), None);
    }

    #[test]
    fn reads_no_record_from_a_file_holding_none() {
        let dir = tempfile::tempdir().expect("a temp directory");
        fs::write(dir.path().join(STAMP), "aa\n").expect("the file written");
        assert_eq!(read(dir.path()), None);
    }

    const DAY: Duration = Duration::from_hours(24);
    const HOUR: Duration = Duration::from_hours(1);

    fn record(tag: &str, immutable: bool) -> Record {
        Record {
            digest: "aa".to_owned(),
            tag: tag.to_owned(),
            immutable,
            checked: None,
        }
    }

    /// The time `seconds` after the Unix epoch.
    fn at(seconds: u64) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(seconds)
    }

    /// A mutable release of `tag` that GitHub confirmed at `checked`.
    fn checked(tag: &str, checked: SystemTime) -> Record {
        let seconds = checked
            .duration_since(SystemTime::UNIX_EPOCH)
            .expect("after the epoch")
            .as_secs();
        Record {
            digest: "aa".to_owned(),
            tag: tag.to_owned(),
            immutable: false,
            checked: Some(seconds),
        }
    }

    #[test]
    fn renders_a_record_as_a_line_of_json() {
        let record = Record {
            digest: "aa".to_owned(),
            tag: "0.33.1".to_owned(),
            immutable: true,
            checked: None,
        };
        assert_eq!(
            record.render().ok(),
            Some("{\"digest\":\"aa\",\"tag\":\"0.33.1\",\"immutable\":true}\n".to_owned())
        );
    }

    #[test]
    fn parses_a_record() {
        assert_eq!(
            Record::parse(r#"{"digest":"aa","tag":"0.33.1","immutable":true}"#),
            Some(record("0.33.1", true))
        );
    }

    #[test]
    fn parses_a_bare_digest_as_nothing_recorded() {
        assert_eq!(Record::parse("aa\n"), None);
    }

    #[test]
    fn parses_an_empty_file_as_nothing_installed() {
        assert_eq!(Record::parse("\n"), None);
    }

    #[test]
    fn is_settled_at_the_immutable_tag_installed() {
        assert!(settled(
            Some(&record("0.33.1", true)),
            "0.33.1",
            at(0),
            None,
            None
        ));
    }

    #[test]
    fn is_unsettled_at_another_tag() {
        assert!(!settled(
            Some(&record("0.33.1", true)),
            "0.34.0",
            at(0),
            None,
            None
        ));
    }

    #[test]
    fn is_unsettled_for_a_mutable_release() {
        assert!(!settled(
            Some(&record("nightly", false)),
            "nightly",
            at(0),
            None,
            None
        ));
    }

    #[test]
    fn is_unsettled_with_nothing_installed() {
        assert!(!settled(None, "0.33.1", at(0), None, None));
    }

    #[test]
    fn renders_when_github_last_confirmed_the_build() {
        let record = Record {
            digest: "aa".to_owned(),
            tag: "nightly".to_owned(),
            immutable: false,
            checked: Some(1_800_000_000),
        };
        assert_eq!(
            record.render().ok(),
            Some("{\"digest\":\"aa\",\"tag\":\"nightly\",\"immutable\":false,\"checked\":1800000000}\n".to_owned())
        );
    }

    #[test]
    fn parses_when_github_last_confirmed_the_build() {
        assert_eq!(
            Record::parse(
                r#"{"digest":"aa","tag":"nightly","immutable":false,"checked":1800000000}"#
            ),
            Some(checked("nightly", at(1_800_000_000)))
        );
    }

    #[test]
    fn is_settled_within_check_every_of_the_last_check() {
        let now = at(1_800_000_000);
        assert!(settled(
            Some(&checked("nightly", now - HOUR)),
            "nightly",
            now,
            Some(DAY),
            None
        ));
    }

    #[test]
    fn is_unsettled_once_check_every_has_passed() {
        let now = at(1_800_000_000);
        assert!(!settled(
            Some(&checked("nightly", now - 2 * DAY)),
            "nightly",
            now,
            Some(DAY),
            None
        ));
    }

    #[test]
    fn is_unsettled_within_check_every_at_another_tag() {
        let now = at(1_800_000_000);
        assert!(!settled(
            Some(&checked("v0.3.0", now - HOUR)),
            "v0.4.0",
            now,
            Some(DAY),
            None
        ));
    }

    #[test]
    fn is_unsettled_by_a_recent_check_without_check_every() {
        let now = at(1_800_000_000);
        assert!(!settled(
            Some(&checked("nightly", now - HOUR)),
            "nightly",
            now,
            None,
            None
        ));
    }

    #[test]
    fn is_unsettled_by_a_check_from_the_future() {
        let now = at(1_800_000_000);
        assert!(!settled(
            Some(&checked("nightly", now + HOUR)),
            "nightly",
            now,
            Some(DAY),
            None
        ));
    }

    #[test]
    fn is_unsettled_by_check_every_when_never_checked() {
        let now = at(1_800_000_000);
        assert!(!settled(
            Some(&record("nightly", false)),
            "nightly",
            now,
            Some(DAY),
            None
        ));
    }

    #[test]
    fn is_settled_at_the_pinned_digest_of_a_mutable_release() {
        /* A pin fixes the bytes, as immutability does, so GitHub needn't be
         * asked again. */
        assert!(settled(
            Some(&record("cli-v1", false)),
            "cli-v1",
            at(0),
            None,
            Some("aa")
        ));
    }

    #[test]
    fn is_unsettled_away_from_the_pinned_digest() {
        assert!(!settled(
            Some(&record("cli-v1", false)),
            "cli-v1",
            at(0),
            None,
            Some("bb")
        ));
    }

    #[test]
    fn is_unsettled_away_from_the_pin_even_from_an_immutable_release() {
        assert!(!settled(
            Some(&record("0.33.1", true)),
            "0.33.1",
            at(0),
            None,
            Some("bb")
        ));
    }

    #[test]
    fn records_when_github_confirmed_the_build() {
        let record = Record {
            digest: "aa".to_owned(),
            tag: "nightly".to_owned(),
            immutable: false,
            checked: None,
        };
        assert_eq!(
            record.checked_at(at(1_800_000_000)).checked,
            Some(1_800_000_000)
        );
    }
}
