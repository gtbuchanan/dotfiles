//! The `Dotfiles.Windows/PathEntry` resource's shell: it reads the variable
//! `plan` decides from, and writes what the plan picks, all through
//! `Effects`.

use crate::effects::Effects;
use crate::in_desired_state;
use crate::instance::Instance;
use crate::plan;
use dotfiles_dsc_resource::Resource;

/// The resource: one entry of a PATH-like variable, as `Instance` describes,
/// reaching the variable through `effects`.
pub struct PathEntry<E> {
    effects: E,
}

impl<E: Effects> PathEntry<E> {
    /// The resource, acting through `effects`.
    pub fn new(effects: E) -> Self {
        Self { effects }
    }

    /// The entries of `instance`'s variable now.
    fn read(&self, instance: &Instance) -> Result<Vec<String>, String> {
        self.effects.read(instance.scope, &instance.variable)
    }

    fn expand(&self) -> impl Fn(&str) -> String {
        |entry| self.effects.expand(entry)
    }
}

impl<E: Effects> Resource for PathEntry<E> {
    type Instance = Instance;

    fn get(&self, instance: &Instance) -> Result<Instance, String> {
        let entries = self.read(instance)?;
        Ok(plan::report(instance, &entries, self.expand(), None))
    }

    fn test(&self, instance: &Instance) -> Result<Instance, String> {
        let entries = self.read(instance)?;
        let settled = in_desired_state(&entries, &instance.desired(), self.expand());
        Ok(plan::report(
            instance,
            &entries,
            self.expand(),
            Some(settled),
        ))
    }

    fn set(&self, instance: &Instance) -> Result<Instance, String> {
        if let Some(entries) = plan::rewrite(instance, &self.read(instance)?, self.expand()) {
            self.effects
                .write(instance.scope, &instance.variable, &entries)?;
        }
        let entries = self.read(instance)?;
        Ok(plan::report(instance, &entries, self.expand(), None))
    }
}
