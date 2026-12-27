//! The `Dotfiles.Windows/VSComponents` resource's shell: it asks vswhere
//! what the installation holds, and runs the installer to change what isn't
//! as asked, all through `Effects`.

use crate::effects::Effects;
use crate::instance::Instance;
use crate::plan::{self, Observed};
use crate::{modified, modify_args};
use dotfiles_dsc_resource::Resource;

/// The resource: components kept installed or uninstalled in one Visual
/// Studio installation, as `Instance` describes, reaching the installer
/// through `effects`.
pub struct VSComponents<E> {
    effects: E,
}

impl<E: Effects> VSComponents<E> {
    /// The resource, acting through `effects`.
    pub fn new(effects: E) -> Self {
        Self { effects }
    }

    /// The installation's state against `instance` now.
    ///
    /// # Errors
    ///
    /// When vswhere fails, or as `plan::observe`.
    fn observe(&self, instance: &Instance) -> Result<Observed, String> {
        plan::observe(instance, &self.effects.vswhere()?)
    }
}

impl<E: Effects> Resource for VSComponents<E> {
    type Instance = Instance;

    fn get(&self, instance: &Instance) -> Result<Instance, String> {
        Ok(instance.report(&self.observe(instance)?.unsettled, None))
    }

    fn test(&self, instance: &Instance) -> Result<Instance, String> {
        let unsettled = self.observe(instance)?.unsettled;
        Ok(instance.report(&unsettled, Some(unsettled.is_settled())))
    }

    fn set(&self, instance: &Instance) -> Result<Instance, String> {
        let before = self.observe(instance)?;
        if before.unsettled.is_settled() {
            return Ok(instance.report(&before.unsettled, None));
        }
        /* Unsettled components mean `observe` found the installation. */
        let path = before.path.ok_or("no installation matches")?;
        let (code, stdout, stderr) = self.effects.setup(&modify_args(&path, &before.unsettled))?;
        if let Some(warning) = plan::notice(&modified(code, &stdout, &stderr)?) {
            self.effects.warn(warning);
        }
        let after = self.observe(instance)?.unsettled;
        plan::verify(&after)?;
        Ok(instance.report(&after, None))
    }
}
