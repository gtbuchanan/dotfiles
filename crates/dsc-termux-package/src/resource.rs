//! The `Dotfiles.Termux/Package` resource's shell: it asks dpkg which
//! packages are missing, and runs the pkg install `plan` picks, all through
//! `Effects`.

use crate::effects::Effects;
use crate::instance::Instance;
use crate::plan;
use crate::{installed, missing};
use dotfiles_dsc_resource::Resource;

/// The resource: a list of Termux packages installed, as `Instance`
/// describes, reaching dpkg and pkg through `effects`.
pub struct Package<E> {
    effects: E,
}

impl<E: Effects> Package<E> {
    /// The resource, acting through `effects`.
    pub fn new(effects: E) -> Self {
        Self { effects }
    }

    /// The packages of `instance` that aren't installed.
    ///
    /// # Errors
    ///
    /// When `dpkg-query` can't be run.
    fn missing(&self, instance: &Instance) -> Result<Vec<String>, String> {
        let installed = installed(&self.effects.query(&instance.packages)?);
        Ok(missing(&instance.packages, &installed))
    }
}

impl<E: Effects> Resource for Package<E> {
    type Instance = Instance;

    fn get(&self, instance: &Instance) -> Result<Instance, String> {
        Ok(instance.actual(self.missing(instance)?, None))
    }

    fn test(&self, instance: &Instance) -> Result<Instance, String> {
        let missing = self.missing(instance)?;
        let settled = missing.is_empty();
        Ok(instance.actual(missing, Some(settled)))
    }

    fn set(&self, instance: &Instance) -> Result<Instance, String> {
        if let Some(args) = plan::install_args(&self.missing(instance)?) {
            self.effects.pkg(&args)?;
        }
        let left = self.missing(instance)?;
        plan::verify(&left)?;
        Ok(instance.actual(left, None))
    }
}
