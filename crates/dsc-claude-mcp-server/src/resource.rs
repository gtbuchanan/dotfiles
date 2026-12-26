//! The `Dotfiles/ClaudeMcpServer` resource's shell: it reads the server
//! Claude holds and runs the `claude` commands that bring it to the
//! instance, all through `Effects`.

use crate::effects::Effects;
use crate::instance::Instance;
use crate::{Server, commands, plan, settled, stored};
use dotfiles_dsc_resource::Resource;

/// The resource: one user-scope MCP server, as `Instance` describes,
/// reaching Claude's config and `claude` through `effects`.
pub struct ClaudeMcpServer<E> {
    effects: E,
}

impl<E: Effects> ClaudeMcpServer<E> {
    /// The resource, acting through `effects`.
    pub fn new(effects: E) -> Self {
        Self { effects }
    }

    /// The server Claude holds under `name` now.
    ///
    /// # Errors
    ///
    /// When Claude's config can't be read, or isn't JSON.
    fn observe(&self, name: &str) -> Result<Option<Server>, String> {
        stored(self.effects.config()?.as_deref(), name)
    }
}

impl<E: Effects> Resource for ClaudeMcpServer<E> {
    type Instance = Instance;

    fn get(&self, instance: &Instance) -> Result<Instance, String> {
        Ok(instance.report(self.observe(&instance.name)?, None))
    }

    fn test(&self, instance: &Instance) -> Result<Instance, String> {
        let desired = instance.desired()?;
        let held = self.observe(&instance.name)?;
        let current = settled(&desired, held.as_ref());
        Ok(instance.report(held, Some(current)))
    }

    fn set(&self, instance: &Instance) -> Result<Instance, String> {
        let desired = instance.desired()?;
        let before = self.observe(&instance.name)?;
        for args in commands(&instance.name, &desired, before.as_ref()) {
            self.effects.claude(&args)?;
        }
        let after = self.observe(&instance.name)?;
        plan::verify(&instance.name, &desired, after.as_ref())?;
        Ok(instance.report(after, None))
    }
}
