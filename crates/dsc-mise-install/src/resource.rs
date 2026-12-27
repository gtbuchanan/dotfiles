//! The `Dotfiles/MiseInstall` resource's shell: it asks mise which pins are
//! missing, and runs `mise install` when any are, all through `Effects`.

use crate::effects::Effects;
use crate::instance::Instance;
use crate::{missing_tools, plan};
use dotfiles_dsc_resource::Resource;

/// The resource: every tool the global mise config pins, installed,
/// reaching mise through `effects`.
pub struct MiseInstall<E> {
    effects: E,
}

impl<E: Effects> MiseInstall<E> {
    /// The resource, acting through `effects`.
    pub fn new(effects: E) -> Self {
        Self { effects }
    }

    /// Each pinned tool not installed, as mise's listing names them. The one
    /// listing decides both whether anything is missing and what, so the two
    /// can't disagree; a pin `mise install` skips stays named, and fails
    /// `set`.
    ///
    /// # Errors
    ///
    /// When mise fails, or prints something other than its listing.
    fn missing(&self) -> Result<Vec<String>, String> {
        missing_tools(&self.effects.list()?)
    }
}

impl<E: Effects> Resource for MiseInstall<E> {
    type Instance = Instance;

    fn get(&self, _instance: &Instance) -> Result<Instance, String> {
        Ok(Instance::report(self.missing()?, false))
    }

    fn test(&self, _instance: &Instance) -> Result<Instance, String> {
        Ok(Instance::report(self.missing()?, true))
    }

    fn set(&self, _instance: &Instance) -> Result<Instance, String> {
        if self.missing()?.is_empty() {
            return Ok(Instance::report(Vec::new(), false));
        }
        self.effects.install()?;
        let left = self.missing()?;
        plan::verify(&left)?;
        Ok(Instance::report(left, false))
    }
}
