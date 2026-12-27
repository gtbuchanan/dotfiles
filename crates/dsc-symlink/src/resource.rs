//! The `Dotfiles/Symlink` resource's shell: it reads what sits at an
//! instance's path, and creates or removes the link as `plan` decides, all
//! through `Effects`.

use crate::effects::Effects;
use crate::in_desired_state;
use crate::instance::Instance;
use crate::plan::{self, Step};
use dotfiles_dsc_resource::Resource;

/// The resource: one symbolic link, as `Instance` describes, reaching it
/// through `effects`.
pub struct Symlink<E> {
    effects: E,
}

impl<E: Effects> Symlink<E> {
    /// The resource, acting through `effects`.
    pub fn new(effects: E) -> Self {
        Self { effects }
    }
}

impl<E: Effects> Resource for Symlink<E> {
    type Instance = Instance;

    fn get(&self, instance: &Instance) -> Result<Instance, String> {
        Ok(instance.report(self.effects.find(&instance.path)?, None))
    }

    fn test(&self, instance: &Instance) -> Result<Instance, String> {
        let found = self.effects.find(&instance.path)?;
        let settled = in_desired_state(instance.exist, &found, &instance.target);
        Ok(instance.report(found, Some(settled)))
    }

    fn set(&self, instance: &Instance) -> Result<Instance, String> {
        let found = self.effects.find(&instance.path)?;
        match plan::step(instance, &found) {
            Step::Keep => {}
            Step::Create => self.effects.create(&instance.path, &instance.target)?,
            Step::Remove => self.effects.remove(&instance.path)?,
        }
        self.get(instance)
    }
}
