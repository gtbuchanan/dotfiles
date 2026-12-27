//! The `Dotfiles.Windows/Shortcut` resource's shell: it reads the link at an
//! instance's path, and writes or removes it as `plan` decides, all through
//! `Effects`.

use crate::effects::Effects;
use crate::in_desired_state;
use crate::instance::Instance;
use crate::plan::{self, Step};
use dotfiles_dsc_resource::Resource;

/// The resource: one shell link, as `Instance` describes, reaching the link
/// through `effects`.
pub struct Shortcut<E> {
    effects: E,
}

impl<E: Effects> Shortcut<E> {
    /// The resource, acting through `effects`.
    pub fn new(effects: E) -> Self {
        Self { effects }
    }
}

impl<E: Effects> Resource for Shortcut<E> {
    type Instance = Instance;

    fn get(&self, instance: &Instance) -> Result<Instance, String> {
        Ok(instance.report(self.effects.target(&instance.path)?, None))
    }

    fn test(&self, instance: &Instance) -> Result<Instance, String> {
        let actual = self.effects.target(&instance.path)?;
        let settled = in_desired_state(instance.exist, actual.as_deref(), &instance.target);
        Ok(instance.report(actual, Some(settled)))
    }

    fn set(&self, instance: &Instance) -> Result<Instance, String> {
        let actual = self.effects.target(&instance.path)?;
        match plan::step(instance, actual.as_deref()) {
            Step::Keep => {}
            Step::Write => self.effects.write(&instance.path, &instance.target)?,
            Step::Remove => self.effects.remove(&instance.path)?,
        }
        Ok(instance.report(self.effects.target(&instance.path)?, None))
    }
}
