//! The `Dotfiles.Windows/AppExecutionAlias` resource's shell: it reads
//! what's at an alias's path, and removes the alias where `step` says to,
//! all through `Effects`.

use crate::effects::Effects;
use crate::instance::Instance;
use crate::{Found, Step, alias_path, in_desired_state, step};
use dotfiles_dsc_resource::Resource;
use std::path::PathBuf;

/// The resource: one app execution alias, as `Instance` describes, reaching
/// it through `effects`.
pub struct AppExecutionAlias<E> {
    effects: E,
}

impl<E: Effects> AppExecutionAlias<E> {
    /// The resource, acting through `effects`.
    pub fn new(effects: E) -> Self {
        Self { effects }
    }

    /// Where `instance`'s alias sits.
    ///
    /// # Errors
    ///
    /// When `LOCALAPPDATA` isn't set, or the name isn't one file name.
    fn path(&self, instance: &Instance) -> Result<PathBuf, String> {
        let local_app_data = self
            .effects
            .local_app_data()
            .ok_or("LOCALAPPDATA isn't set")?;
        alias_path(&local_app_data, &instance.name)
    }
}

impl<E: Effects> Resource for AppExecutionAlias<E> {
    type Instance = Instance;

    fn get(&self, instance: &Instance) -> Result<Instance, String> {
        let found = self.effects.find(&self.path(instance)?)?;
        Ok(instance.report(found, None))
    }

    fn test(&self, instance: &Instance) -> Result<Instance, String> {
        let found = self.effects.find(&self.path(instance)?)?;
        Ok(instance.report(found, Some(in_desired_state(instance.exist, found))))
    }

    fn set(&self, instance: &Instance) -> Result<Instance, String> {
        let path = self.path(instance)?;
        let found = self.effects.find(&path)?;
        let after = match step(instance.exist, found)? {
            Step::Leave => found,
            Step::Remove => {
                self.effects.remove(&path)?;
                Found::Missing
            }
        };
        Ok(instance.report(after, None))
    }
}
