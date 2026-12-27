//! The `Dotfiles/SymlinkList` resource's shell: it reads the source and the
//! directory of links, and creates and removes the links `plan` names, all
//! through `Effects`.

use super::effects::Effects;
use super::instance::Instance;
use super::{Plan, blocked, plan};
use dotfiles_dsc_resource::Resource;

/// The resource: a directory of links into a source, as `Instance`
/// describes, reaching both through `effects`.
pub struct SymlinkList<E> {
    effects: E,
}

impl<E: Effects> SymlinkList<E> {
    /// The resource, acting through `effects`.
    pub fn new(effects: E) -> Self {
        Self { effects }
    }

    /// The children of `instance`'s source to link: its directories,
    /// holding the marker where one is given.
    ///
    /// # Errors
    ///
    /// When the source exists but can't be read.
    fn children(&self, instance: &Instance) -> Result<Vec<String>, String> {
        Ok(self
            .effects
            .entries(&instance.source)?
            .into_iter()
            .filter(|name| {
                let dir = instance.source.join(name);
                self.effects.is_dir(&dir)
                    && instance
                        .marker
                        .as_ref()
                        .is_none_or(|marker| self.effects.is_file(&dir.join(marker)))
            })
            .collect())
    }

    /// What `instance`'s directory of links needs now.
    ///
    /// # Errors
    ///
    /// When either directory, or an entry of the links, can't be read.
    fn plan(&self, instance: &Instance) -> Result<Plan, String> {
        let entries = self
            .effects
            .entries(&instance.path)?
            .into_iter()
            .map(|name| {
                self.effects
                    .find(&instance.path.join(&name))
                    .map(|found| (name, found))
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(plan(&instance.source, &self.children(instance)?, &entries))
    }
}

impl<E: Effects> Resource for SymlinkList<E> {
    type Instance = Instance;

    fn get(&self, instance: &Instance) -> Result<Instance, String> {
        Ok(instance.report(self.plan(instance)?, false))
    }

    fn test(&self, instance: &Instance) -> Result<Instance, String> {
        Ok(instance.report(self.plan(instance)?, true))
    }

    fn set(&self, instance: &Instance) -> Result<Instance, String> {
        let needed = self.plan(instance)?;
        for name in &needed.missing {
            self.effects
                .create(&instance.path.join(name), &instance.source.join(name))?;
        }
        for name in &needed.stale {
            self.effects.remove(&instance.path.join(name))?;
        }
        for name in &needed.blocked {
            self.effects
                .warn(&blocked(&instance.path.join(name), &instance.source));
        }
        Ok(instance.report(self.plan(instance)?, false))
    }
}
