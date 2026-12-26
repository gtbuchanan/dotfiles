//! The `Dotfiles/GitHubReleaseAsset` resource's shell: it gathers what
//! `plan` decides from, asks GitHub only when the plan needs it to, and
//! carries out what the plan decides, all through `Effects`.

use crate::effects::Effects;
use crate::instance::Instance;
use crate::plan::{self, Action, Facts, Need, Operation};
use crate::record;
use crate::release::{self, Asset};
use dotfiles_dsc_resource::Resource;
use std::fs;

/// The resource: one release asset extracted into a directory, as `Instance`
/// describes, reaching outside the process through `effects`.
pub struct GitHubReleaseAsset<E> {
    effects: E,
}

impl<E: Effects> GitHubReleaseAsset<E> {
    /// The resource, acting through `effects`.
    pub fn new(effects: E) -> Self {
        Self { effects }
    }

    /// What the plan decides about `instance` from.
    ///
    /// # Errors
    ///
    /// When the instance's `checkEvery` or unpacking properties are invalid.
    fn facts<'a>(&self, instance: &'a Instance) -> Result<Facts<'a>, String> {
        instance.unpack()?;
        Ok(Facts {
            instance,
            installed: record::read(&instance.path),
            present: instance.path.exists(),
            now: self.effects.now(),
            check_every: instance.check_every()?,
        })
    }

    /// The asset GitHub serves now for `instance` when `need` asks for it,
    /// or none when it doesn't or GitHub can't be reached.
    ///
    /// # Errors
    ///
    /// When GitHub serves a build other than the one pinned, among the
    /// reasons `release::asset` gives.
    fn latest(&self, instance: &Instance, need: &Need) -> Result<Option<Asset>, String> {
        if *need == Need::Nothing {
            return Ok(None);
        }
        match self.effects.release(&instance.repo, &instance.tag) {
            Ok(json) => release::asset(&json, &instance.asset, instance.immutability())
                .and_then(|asset| release::verified(asset, instance.pinned()))
                .map(Some),
            Err(error) => {
                eprintln!("dsc-github-release-asset: {error}");
                Ok(None)
            }
        }
    }

    /// Carries out `action` on `instance`'s install.
    ///
    /// # Errors
    ///
    /// When the install, the record or the removal fails.
    fn act(&self, instance: &Instance, action: Action) -> Result<(), String> {
        match action {
            Action::Keep => Ok(()),
            Action::Install { asset, record } => self.effects.install(
                &instance.path,
                &asset,
                &instance.unpack()?,
                &record.render()?,
            ),
            Action::Confirm(record) => record::write(&instance.path, &record),
            Action::Remove => fs::remove_dir_all(&instance.path)
                .map_err(|error| format!("couldn't remove the install: {error}")),
        }
    }
}

/// `instance` as its directory records it now, and whether that is its
/// desired state when known.
fn state(instance: &Instance, in_desired_state: Option<bool>) -> Instance {
    let digest = record::read(&instance.path).map(|record| record.digest);
    instance.actual(digest, in_desired_state)
}

impl<E: Effects> Resource for GitHubReleaseAsset<E> {
    type Instance = Instance;

    fn get(&self, instance: &Instance) -> Result<Instance, String> {
        Ok(state(instance, None))
    }

    fn test(&self, instance: &Instance) -> Result<Instance, String> {
        let facts = self.facts(instance)?;
        let latest = self.latest(instance, &plan::need(&facts, Operation::Test))?;
        let in_desired_state = plan::in_desired_state(&facts, latest.as_ref());
        Ok(state(instance, Some(in_desired_state)))
    }

    fn set(&self, instance: &Instance) -> Result<Instance, String> {
        let facts = self.facts(instance)?;
        let latest = self.latest(instance, &plan::need(&facts, Operation::Set))?;
        self.act(instance, plan::decide(&facts, latest)?)?;
        Ok(state(instance, None))
    }
}
