//! The `Dotfiles/VSCodeExtension` resource's shell: it asks `code` which
//! extensions are installed, and runs the one `code` command that settles
//! the rest, all through `Effects`.

use crate::effects::Effects;
use crate::instance::Instance;
use crate::{Unsettled, plan, settle_args};
use dotfiles_dsc_resource::Resource;

/// The resource: a list of VS Code extensions kept installed or absent, as
/// `Instance` describes, reaching `code` through `effects`.
pub struct VSCodeExtension<E> {
    effects: E,
}

impl<E: Effects> VSCodeExtension<E> {
    /// The resource, acting through `effects`.
    pub fn new(effects: E) -> Self {
        Self { effects }
    }

    /// How far VS Code is from `instance` now.
    ///
    /// # Errors
    ///
    /// When `code` fails, or `instance` asks for extensions and VS Code
    /// isn't on PATH.
    fn observe(&self, instance: &Instance) -> Result<Unsettled, String> {
        plan::observe(instance, self.effects.list()?.as_deref())
    }
}

impl<E: Effects> Resource for VSCodeExtension<E> {
    type Instance = Instance;

    fn get(&self, instance: &Instance) -> Result<Instance, String> {
        Ok(instance.report(&self.observe(instance)?, None))
    }

    fn test(&self, instance: &Instance) -> Result<Instance, String> {
        let unsettled = self.observe(instance)?;
        Ok(instance.report(&unsettled, Some(unsettled.is_settled())))
    }

    fn set(&self, instance: &Instance) -> Result<Instance, String> {
        let before = self.observe(instance)?;
        if before.is_settled() {
            return Ok(instance.report(&before, None));
        }
        self.effects.code(&settle_args(&before))?;
        let after = self.observe(instance)?;
        plan::verify(&after)?;
        Ok(instance.report(&after, None))
    }
}
