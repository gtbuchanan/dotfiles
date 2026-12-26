//! The `Dotfiles/Download` resource's shell: it gathers what `plan` decides
//! from, fetches the sums file only when the plan needs it, and carries out
//! what the plan decides, all through `Effects`.

use crate::effects::Effects;
use crate::instance::Instance;
use crate::plan::{self, Action, Facts, Need};
use crate::record;
use dotfiles_dsc_resource::Resource;
use std::fs;

/// The resource: one download installed into a directory, as `Instance`
/// describes, reaching outside the process through `effects`.
pub struct Download<E> {
    effects: E,
}

impl<E: Effects> Download<E> {
    /// The resource, acting through `effects`.
    pub fn new(effects: E) -> Self {
        Self { effects }
    }

    /// The sums file's text when `need` asks for it.
    ///
    /// # Errors
    ///
    /// When it can't be fetched.
    fn sums(&self, need: Need) -> Result<Option<String>, String> {
        match need {
            Need::Nothing => Ok(None),
            Need::Sums(url) => self.effects.sums(&url).map(Some),
        }
    }

    /// Carries out `action` on `instance`'s install.
    ///
    /// # Errors
    ///
    /// When the install or the removal fails.
    fn act(&self, instance: &Instance, action: Action) -> Result<(), String> {
        match action {
            Action::Keep => Ok(()),
            Action::Install { digest, record } => self.effects.install(
                &instance.path,
                &instance.url,
                &digest,
                &instance.unpack()?,
                &record.render()?,
            ),
            Action::Remove => fs::remove_dir_all(&instance.path)
                .map_err(|error| format!("couldn't remove the install: {error}")),
        }
    }
}

/// What the plan decides about `instance` from.
///
/// # Errors
///
/// When the instance can't be applied.
fn facts(instance: &Instance) -> Result<Facts<'_>, String> {
    instance.validate()?;
    Ok(Facts {
        instance,
        installed: record::read(&instance.path),
    })
}

/// `instance` as its directory records it now, and whether that is its
/// desired state when known.
fn state(instance: &Instance, in_desired_state: Option<bool>) -> Instance {
    let digest = record::read(&instance.path).map(|record| record.digest);
    instance.actual(digest, in_desired_state)
}

impl<E: Effects> Resource for Download<E> {
    type Instance = Instance;

    fn get(&self, instance: &Instance) -> Result<Instance, String> {
        Ok(state(instance, None))
    }

    fn test(&self, instance: &Instance) -> Result<Instance, String> {
        let facts = facts(instance)?;
        Ok(state(instance, Some(plan::in_desired_state(&facts))))
    }

    fn set(&self, instance: &Instance) -> Result<Instance, String> {
        let facts = facts(instance)?;
        let sums = self.sums(plan::need(&facts)?)?;
        self.act(instance, plan::decide(&facts, sums.as_deref())?)?;
        Ok(state(instance, None))
    }
}
