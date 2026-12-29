//! What `test` and `set` decide about an instance, as pure functions of what
//! the resource found: whether the sums file must be fetched, and what to do
//! once it has or hasn't been.

use crate::error::Error;
use crate::instance::Instance;
use crate::record::{self, Record};
use crate::source::{self, Source};
use crate::sums;

/// What `set` must learn before it can decide.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Need {
    /// Nothing: the instance and its install decide on their own.
    Nothing,
    /// The sums file at this URL, for the sha256 to install.
    Sums(String),
}

/// What `set` does.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Action {
    /// Nothing: the install is the desired state.
    Keep,
    /// Install the download, which must have the sha256 `digest`, recording
    /// `record` beside it.
    Install { digest: String, record: Record },
    /// Remove the install directory.
    Remove,
}

/// What the resource found about an instance before deciding.
pub(crate) struct Facts<'a> {
    pub(crate) instance: &'a Instance,
    /// What the install directory records about the download in it.
    pub(crate) installed: Option<Record>,
}

/// Whether `facts` describe the desired state.
pub(crate) fn in_desired_state(facts: &Facts<'_>) -> bool {
    let instance = facts.instance;
    record::in_desired_state(
        instance.exist.0,
        facts.installed.as_ref(),
        &instance.url,
        instance.sha256.as_deref(),
    )
}

/// What `set` must learn about `facts` before it can decide.
///
/// # Errors
///
/// When the download must be looked up in a sums file and its URL names no
/// file to look up.
pub(crate) fn need(facts: &Facts<'_>) -> Result<Need, Error> {
    if !facts.instance.exist.0 || in_desired_state(facts) {
        return Ok(Need::Nothing);
    }
    match facts.instance.source()? {
        Source::Digest(_) => Ok(Need::Nothing),
        Source::Sums(checksums) => {
            name(facts.instance)?;
            Ok(Need::Sums(checksums))
        }
    }
}

/// What `set` does about `facts`, given `sums`, the sums file's text when
/// `need` asked for it.
///
/// # Errors
///
/// When the sums file publishes no sha256 for the download, or wasn't
/// fetched.
pub(crate) fn decide(facts: &Facts<'_>, sums: Option<&str>) -> Result<Action, Error> {
    let instance = facts.instance;
    if in_desired_state(facts) {
        return Ok(Action::Keep);
    }
    if !instance.exist.0 {
        return Ok(Action::Remove);
    }
    let digest = match instance.source()? {
        Source::Digest(digest) => digest,
        Source::Sums(checksums) => {
            let name = name(instance)?;
            let text = sums.ok_or_else(|| Error::SumsUnfetched {
                checksums: checksums.clone(),
            })?;
            sums::lookup(text, name).ok_or_else(|| Error::NoSha256 {
                checksums: checksums.clone(),
                name: name.to_owned(),
            })?
        }
    };
    let record = Record {
        url: instance.url.clone(),
        digest: digest.clone(),
    };
    Ok(Action::Install { digest, record })
}

/// The file name a sums file lists the download under.
fn name(instance: &Instance) -> Result<&str, Error> {
    source::file_name(&instance.url).ok_or_else(|| Error::NoFileName {
        url: instance.url.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instance::fixtures::{URL, instance};
    use serde_json::{Value, json};
    use std::path::Path;

    const SUMS: &str = "https://example.test/v1/checksums.txt";

    fn with(extra: &Value) -> Instance {
        instance(Path::new("tool"), extra)
    }

    /// An instance whose sha256 comes from `SUMS`.
    fn from_sums() -> Instance {
        with(&json!({"checksums": SUMS}))
    }

    /// A record of a download from `url` with `digest`.
    fn installed(url: &str, digest: &str) -> Record {
        Record {
            url: url.to_owned(),
            digest: digest.to_owned(),
        }
    }

    fn facts(instance: &Instance, installed: impl Into<Option<Record>>) -> Facts<'_> {
        Facts {
            instance,
            installed: installed.into(),
        }
    }

    #[test]
    fn tests_an_install_of_another_digest_than_the_instance_gives_as_out_of_state() {
        let instance = with(&json!({"sha256": "bb"}));
        let facts = facts(&instance, installed(URL, "aa"));
        assert!(!in_desired_state(&facts));
    }

    #[test]
    fn needs_nothing_to_set_an_install_from_its_url() {
        let instance = from_sums();
        let facts = facts(&instance, installed(URL, "aa"));
        assert_eq!(need(&facts).ok(), Some(Need::Nothing));
    }

    #[test]
    fn needs_nothing_to_install_a_download_whose_sha256_the_instance_gives() {
        let instance = with(&json!({"sha256": "aa"}));
        assert_eq!(need(&facts(&instance, None)).ok(), Some(Need::Nothing));
    }

    #[test]
    fn needs_the_sums_file_to_install_a_download_it_publishes() {
        let instance = from_sums();
        assert_eq!(
            need(&facts(&instance, None)).ok(),
            Some(Need::Sums(SUMS.to_owned()))
        );
    }

    #[test]
    fn needs_nothing_to_remove_an_unwanted_install() {
        let instance = with(&json!({"checksums": SUMS, "_exist": false}));
        let facts = facts(&instance, installed(URL, "aa"));
        assert_eq!(need(&facts).ok(), Some(Need::Nothing));
    }

    #[test]
    fn refuses_to_look_up_a_download_whose_url_names_no_file() {
        let instance: Instance = serde_json::from_value(json!({
            "url": "https://example.test/v1/",
            "path": "tool",
            "checksums": SUMS,
        }))
        .expect("an instance");
        assert!(matches!(
            need(&facts(&instance, None)),
            Err(Error::NoFileName { url }) if url == "https://example.test/v1/"
        ));
    }

    #[test]
    fn installs_the_sha256_the_instance_gives() {
        let instance = with(&json!({"sha256": "AA"}));
        assert_eq!(
            decide(&facts(&instance, None), None).ok(),
            Some(Action::Install {
                digest: "aa".to_owned(),
                record: installed(URL, "aa"),
            })
        );
    }

    #[test]
    fn installs_the_sha256_the_sums_file_publishes() {
        let instance = from_sums();
        let sums = "bb  other.tar.gz\naa  tool.tar.gz\n";
        let action = decide(&facts(&instance, None), Some(sums));
        assert!(matches!(action, Ok(Action::Install { digest, .. }) if digest == "aa"));
    }

    #[test]
    fn fails_when_the_sums_file_publishes_no_sha256_for_the_download() {
        let instance = from_sums();
        let sums = "bb  other.tar.gz\n";
        assert!(matches!(
            decide(&facts(&instance, None), Some(sums)),
            Err(Error::NoSha256 { name, .. }) if name == "tool.tar.gz"
        ));
    }

    #[test]
    fn replaces_an_install_from_another_url() {
        let instance = with(&json!({"sha256": "bb"}));
        let facts = facts(
            &instance,
            installed("https://example.test/v0/tool.tar.gz", "aa"),
        );
        let action = decide(&facts, None);
        assert!(matches!(action, Ok(Action::Install { record, .. }) if record.url == URL));
    }

    #[test]
    fn keeps_an_install_from_its_url() {
        let instance = from_sums();
        let facts = facts(&instance, installed(URL, "aa"));
        assert_eq!(decide(&facts, None).ok(), Some(Action::Keep));
    }

    #[test]
    fn removes_an_unwanted_install() {
        let instance = with(&json!({"sha256": "aa", "_exist": false}));
        let facts = facts(&instance, installed(URL, "aa"));
        assert_eq!(decide(&facts, None).ok(), Some(Action::Remove));
    }

    #[test]
    fn keeps_nothing_installed_when_nothing_is_wanted() {
        let instance = with(&json!({"sha256": "aa", "_exist": false}));
        assert_eq!(
            decide(&facts(&instance, None), None).ok(),
            Some(Action::Keep)
        );
    }
}
