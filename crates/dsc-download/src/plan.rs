//! What `test` and `set` decide about an instance, as pure functions of what
//! the resource found: whether the sums file must be fetched, and what to do
//! once it has or hasn't been.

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
        instance.exist,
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
pub(crate) fn need(facts: &Facts<'_>) -> Result<Need, String> {
    if !facts.instance.exist || in_desired_state(facts) {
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
pub(crate) fn decide(facts: &Facts<'_>, sums: Option<&str>) -> Result<Action, String> {
    let instance = facts.instance;
    if in_desired_state(facts) {
        return Ok(Action::Keep);
    }
    if !instance.exist {
        return Ok(Action::Remove);
    }
    let digest = match instance.source()? {
        Source::Digest(digest) => digest,
        Source::Sums(checksums) => {
            let name = name(instance)?;
            let text = sums.ok_or_else(|| format!("{checksums} wasn't fetched"))?;
            sums::lookup(text, name)
                .ok_or_else(|| format!("{checksums} publishes no sha256 for {name}"))?
        }
    };
    let record = Record {
        url: instance.url.clone(),
        digest: digest.clone(),
    };
    Ok(Action::Install { digest, record })
}

/// The file name a sums file lists the download under.
fn name(instance: &Instance) -> Result<&str, String> {
    source::file_name(&instance.url)
        .ok_or_else(|| format!("{} names no file to look up", instance.url))
}
