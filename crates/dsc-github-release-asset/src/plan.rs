//! What `test` and `set` decide about an instance, as pure functions of what
//! the resource found: whether GitHub must be asked, and what to do once it
//! has or hasn't been.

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
    if !instance.exist || settled(facts) || pin_decides {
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
pub(crate) fn decide(facts: &Facts<'_>, latest: Option<Asset>) -> Result<Action, String> {
    if !facts.instance.exist {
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
        let asset =
            latest.ok_or("GitHub can't be reached, and the desired build isn't installed")?;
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
    facts.instance.exist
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
    crate::release::in_desired_state(facts.instance.exist, installed, latest)
}
