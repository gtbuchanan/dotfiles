//! The `Dotfiles.Termux/Deb` resource's shell: it asks dpkg what `plan`
//! decides from, and runs the apt-get commands the plan picks, all through
//! `Effects`.

use crate::effects::Effects;
use crate::installed_version;
use crate::instance::Instance;
use crate::plan;
use dotfiles_dsc_resource::Resource;

/// The resource: one package installed from a local `.deb`, as `Instance`
/// describes, reaching dpkg and apt through `effects`.
pub struct Deb<E> {
    effects: E,
}

impl<E: Effects> Deb<E> {
    /// The resource, acting through `effects`.
    pub fn new(effects: E) -> Self {
        Self { effects }
    }

    /// The version of `instance`'s package installed now.
    ///
    /// # Errors
    ///
    /// When `dpkg-query` can't be run.
    fn installed(&self, instance: &Instance) -> Result<Option<String>, String> {
        Ok(installed_version(&self.effects.query(&instance.package)?))
    }
}

impl<E: Effects> Resource for Deb<E> {
    type Instance = Instance;

    fn get(&self, instance: &Instance) -> Result<Instance, String> {
        Ok(instance.actual(self.installed(instance)?, None))
    }

    fn test(&self, instance: &Instance) -> Result<Instance, String> {
        let installed = self.installed(instance)?;
        let in_desired_state = plan::in_desired_state(instance, installed.as_deref());
        Ok(instance.actual(installed, Some(in_desired_state)))
    }

    fn set(&self, instance: &Instance) -> Result<Instance, String> {
        let before = self.installed(instance)?;
        for args in plan::steps(instance, before.as_deref())? {
            self.effects.apt_get(&args)?;
        }
        let after = self.installed(instance)?;
        plan::verify(instance, after.as_deref())?;
        Ok(instance.actual(after, None))
    }
}
