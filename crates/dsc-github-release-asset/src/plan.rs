//! What `test` and `set` decide about an instance, as pure functions of what
//! the resource found: whether GitHub must be asked, and what to do once it
//! has or hasn't been.

use crate::error::Error;
use crate::instance::Instance;
use crate::record::{self, Record};
use crate::release::{Asset, Latest};
use std::time::{Duration, SystemTime};

/// Which operation is deciding.
#[derive(Clone, Copy)]
pub(crate) enum Operation {
    Test,
    Set,
}

/// What an operation must learn before it can decide.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Need {
    /// Nothing: the instance and its install decide on their own.
    Nothing,
    /// The asset GitHub serves now.
    Latest,
}

/// What `set` does.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Action {
    /// Nothing: the install is the desired state.
    Keep,
    /// Install `asset`, recording `record` beside it.
    Install { asset: Asset, record: Record },
    /// Record that GitHub confirmed the install, as `record`.
    Confirm(Record),
    /// Remove the install directory.
    Remove,
}

/// What the resource found about an instance before deciding.
pub(crate) struct Facts<'a> {
    pub(crate) instance: &'a Instance,
    /// What the install directory records about the build in it.
    pub(crate) installed: Option<Record>,
    /// Whether the install directory exists, with or without a record.
    pub(crate) present: bool,
    pub(crate) now: SystemTime,
    pub(crate) check_every: Option<Duration>,
}

/// What `operation` must learn about `facts` before it can decide.
pub(crate) fn need(facts: &Facts<'_>, operation: Operation) -> Need {
    let instance = facts.instance;
    /* A pin names the desired build, so only an unpinned test asks GitHub
     * which build is current; set still asks, for where to download it. */
    let pin_decides = matches!(operation, Operation::Test) && instance.pinned().is_some();
    if !instance.exist.0 || settled(facts) || pin_decides {
        Need::Nothing
    } else {
        Need::Latest
    }
}

/// Whether `facts` describe the desired state, given `latest`, the asset
/// GitHub serves when it was asked and could be reached.
pub(crate) fn in_desired_state(facts: &Facts<'_>, latest: Option<&Asset>) -> bool {
    settled(facts) || matches(facts, latest)
}

/// What `set` does about `facts`, given `latest`, the asset GitHub serves
/// when it was asked and could be reached.
///
/// # Errors
///
/// When the desired build isn't installed and GitHub couldn't be reached to
/// install it.
pub(crate) fn decide(facts: &Facts<'_>, latest: Option<Asset>) -> Result<Action, Error> {
    if !facts.instance.exist.0 {
        return Ok(if facts.present {
            Action::Remove
        } else {
            Action::Keep
        });
    }
    if settled(facts) {
        return Ok(Action::Keep);
    }
    if !matches(facts, latest.as_ref()) {
        let asset = latest.ok_or(Error::GitHubUnreachableUninstalled)?;
        let record = Record {
            digest: asset.digest.clone(),
            tag: facts.instance.tag.clone(),
            immutable: asset.immutable,
            checked: None,
        }
        .checked_at(facts.now);
        return Ok(Action::Install { asset, record });
    }
    Ok(match (&facts.installed, latest, facts.check_every) {
        (Some(installed), Some(_), Some(_)) => {
            Action::Confirm(installed.clone().checked_at(facts.now))
        }
        _ => Action::Keep,
    })
}

/// Whether GitHub needn't be asked about the install: it's from an immutable
/// release of the instance's tag, or GitHub confirmed it within
/// `check_every`.
fn settled(facts: &Facts<'_>) -> bool {
    facts.instance.exist.0
        && record::settled(
            facts.installed.as_ref(),
            &facts.instance.tag,
            facts.now,
            facts.check_every,
            facts.instance.pinned(),
        )
}

/// Whether the install matches the pin, or without one, `latest`.
fn matches(facts: &Facts<'_>, latest: Option<&Asset>) -> bool {
    let latest = match (facts.instance.pinned(), latest) {
        (Some(pinned), _) => Latest::Known(pinned),
        (None, Some(asset)) => Latest::Known(&asset.digest),
        (None, None) => Latest::Unreachable,
    };
    let installed = facts
        .installed
        .as_ref()
        .map(|record| record.digest.as_str());
    crate::release::in_desired_state(facts.instance.exist.0, installed, latest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instance::fixtures::instance;
    use serde_json::{Value, json};
    use std::path::Path;

    const NOW: u64 = 1_000_000;

    fn now() -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(NOW)
    }

    /// An install of `digest` from 1.0.0.
    fn installed(digest: &str, immutable: bool, checked: Option<u64>) -> Record {
        Record {
            digest: digest.to_owned(),
            tag: "1.0.0".to_owned(),
            immutable,
            checked,
        }
    }

    /// What the resource finds about `instance` with `installed`, or
    /// nothing, in its directory.
    fn facts(instance: &Instance, installed: impl Into<Option<Record>>) -> Facts<'_> {
        let installed = installed.into();
        Facts {
            instance,
            present: installed.is_some(),
            installed,
            now: now(),
            check_every: instance.check_every().expect("a duration"),
        }
    }

    fn with(extra: &Value) -> Instance {
        instance(Path::new("tool"), extra)
    }

    /// The properties of an instance that accepts a mutable release.
    fn mutable() -> Value {
        json!({"requireImmutable": false})
    }

    /// The asset GitHub serves with `digest`.
    fn serving(digest: &str, immutable: bool) -> Asset {
        Asset {
            url: format!("https://example.test/{digest}"),
            digest: digest.to_owned(),
            immutable,
        }
    }

    #[test]
    fn needs_nothing_to_test_an_immutable_install_of_its_tag() {
        let instance = with(&json!({}));
        let facts = facts(&instance, installed("aa", true, None));
        assert_eq!(need(&facts, Operation::Test), Need::Nothing);
    }

    #[test]
    fn needs_nothing_to_set_an_immutable_install_of_its_tag() {
        let instance = with(&json!({}));
        let facts = facts(&instance, installed("aa", true, None));
        assert_eq!(need(&facts, Operation::Set), Need::Nothing);
    }

    #[test]
    fn needs_nothing_to_test_a_mutable_install_github_confirmed_recently() {
        let instance = with(&json!({"requireImmutable": false, "checkEvery": "1h"}));
        let facts = facts(&instance, installed("aa", false, Some(NOW - 60)));
        assert_eq!(need(&facts, Operation::Test), Need::Nothing);
    }

    #[test]
    fn needs_the_latest_build_to_test_a_mutable_install() {
        let instance = with(&mutable());
        let facts = facts(&instance, installed("aa", false, None));
        assert_eq!(need(&facts, Operation::Test), Need::Latest);
    }

    #[test]
    fn needs_nothing_to_test_an_install_against_its_pin() {
        let instance = with(&json!({"digest": "aa"}));
        let facts = facts(&instance, installed("cc", false, None));
        assert_eq!(need(&facts, Operation::Test), Need::Nothing);
    }

    #[test]
    fn needs_the_latest_build_to_set_a_pin_not_installed() {
        let instance = with(&json!({"digest": "aa"}));
        let facts = facts(&instance, installed("cc", false, None));
        assert_eq!(need(&facts, Operation::Set), Need::Latest);
    }

    #[test]
    fn needs_nothing_to_set_an_unwanted_install() {
        let instance = with(&json!({"_exist": false}));
        let facts = facts(&instance, installed("aa", true, None));
        assert_eq!(need(&facts, Operation::Set), Need::Nothing);
    }

    #[test]
    fn tests_an_install_github_confirmed_recently_as_in_state_whatever_it_serves() {
        let instance = with(&json!({"requireImmutable": false, "checkEvery": "1h"}));
        let facts = facts(&instance, installed("aa", false, Some(NOW - 60)));
        assert!(in_desired_state(&facts, Some(&serving("bb", false))));
    }

    #[test]
    fn tests_an_install_behind_the_build_github_serves_as_out_of_state() {
        let instance = with(&mutable());
        let facts = facts(&instance, installed("aa", false, None));
        assert!(!in_desired_state(&facts, Some(&serving("bb", false))));
    }

    #[test]
    fn tests_an_install_of_the_build_github_serves_as_in_state() {
        let instance = with(&mutable());
        let facts = facts(&instance, installed("aa", false, None));
        assert!(in_desired_state(&facts, Some(&serving("aa", false))));
    }

    #[test]
    fn tests_an_install_as_in_state_when_github_is_unreachable() {
        let instance = with(&mutable());
        let facts = facts(&instance, installed("aa", false, None));
        assert!(in_desired_state(&facts, None));
    }

    #[test]
    fn tests_an_install_of_another_build_than_its_pin_as_out_of_state() {
        let instance = with(&json!({"digest": "aa"}));
        let facts = facts(&instance, installed("cc", false, None));
        assert!(!in_desired_state(&facts, None));
    }

    #[test]
    fn tests_an_unwanted_install_as_out_of_state() {
        let instance = with(&json!({"_exist": false}));
        let facts = facts(&instance, installed("aa", true, None));
        assert!(!in_desired_state(&facts, None));
    }

    #[test]
    fn installs_the_build_github_serves_when_nothing_is_installed() {
        let instance = with(&json!({}));
        let facts = facts(&instance, None);
        assert_eq!(
            decide(&facts, Some(serving("aa", true))).ok(),
            Some(Action::Install {
                asset: serving("aa", true),
                record: Record {
                    digest: "aa".to_owned(),
                    tag: "1.0.0".to_owned(),
                    immutable: true,
                    checked: Some(NOW),
                },
            })
        );
    }

    #[test]
    fn installs_the_build_github_serves_over_an_older_one() {
        let instance = with(&mutable());
        let facts = facts(&instance, installed("aa", false, None));
        let action = decide(&facts, Some(serving("bb", false)));
        assert!(matches!(action, Ok(Action::Install { asset, .. }) if asset.digest == "bb"));
    }

    #[test]
    fn keeps_an_install_of_the_build_github_serves() {
        let instance = with(&mutable());
        let facts = facts(&instance, installed("aa", false, None));
        assert_eq!(
            decide(&facts, Some(serving("aa", false))).ok(),
            Some(Action::Keep)
        );
    }

    #[test]
    fn keeps_an_install_github_confirmed_recently_whatever_it_serves() {
        let instance = with(&json!({"requireImmutable": false, "checkEvery": "1h"}));
        let facts = facts(&instance, installed("aa", false, Some(NOW - 60)));
        assert_eq!(
            decide(&facts, Some(serving("bb", false))).ok(),
            Some(Action::Keep)
        );
    }

    #[test]
    fn fails_with_nothing_installed_when_github_is_unreachable() {
        let instance = with(&json!({}));
        let facts = facts(&instance, None);
        assert!(matches!(
            decide(&facts, None),
            Err(Error::GitHubUnreachableUninstalled)
        ));
    }

    #[test]
    fn confirms_a_mutable_install_github_still_serves() {
        let instance = with(&json!({"requireImmutable": false, "checkEvery": "1h"}));
        let facts = facts(&instance, installed("aa", false, Some(NOW - 7200)));
        assert_eq!(
            decide(&facts, Some(serving("aa", false))).ok(),
            Some(Action::Confirm(Record {
                digest: "aa".to_owned(),
                tag: "1.0.0".to_owned(),
                immutable: false,
                checked: Some(NOW),
            }))
        );
    }

    #[test]
    fn removes_an_unwanted_install() {
        let instance = with(&json!({"_exist": false}));
        let facts = facts(&instance, installed("aa", true, None));
        assert_eq!(decide(&facts, None).ok(), Some(Action::Remove));
    }

    #[test]
    fn removes_an_unwanted_directory_without_a_record() {
        let instance = with(&json!({"_exist": false}));
        let facts = Facts {
            present: true,
            ..facts(&instance, None)
        };
        assert_eq!(decide(&facts, None).ok(), Some(Action::Remove));
    }

    #[test]
    fn keeps_nothing_installed_when_nothing_is_wanted() {
        let instance = with(&json!({"_exist": false}));
        let facts = facts(&instance, None);
        assert_eq!(decide(&facts, None).ok(), Some(Action::Keep));
    }
}
