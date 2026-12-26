//! The `Dotfiles/PnpmGlobal` resource's shell: it asks pnpm what `plan`
//! decides from, and runs the commands the plan picks, all through
//! `Effects`.

use crate::effects::Effects;
use crate::instance::Instance;
use crate::plan::{self, Observed};
use dotfiles_dsc_resource::Resource;

/// The resource: a list of pnpm globals at pinned versions, as `Instance`
/// describes, reaching pnpm through `effects`.
pub struct PnpmGlobal<E> {
    effects: E,
}

impl<E: Effects> PnpmGlobal<E> {
    /// The resource, acting through `effects`.
    pub fn new(effects: E) -> Self {
        Self { effects }
    }

    /// Runs pnpm for `instance` with `args`. Its standard output.
    fn run(&self, instance: &Instance, args: &[String]) -> Result<String, String> {
        self.effects.pnpm(instance.pnpm_home.as_deref(), args)
    }

    /// What pnpm holds now, against what `instance` asks for.
    ///
    /// # Errors
    ///
    /// When the instance can't be applied, or pnpm fails or answers what
    /// can't be read.
    fn observe(&self, instance: &Instance) -> Result<Observed, String> {
        let wanted = plan::wanted(instance)?;
        let listing = self.run(instance, &plan::list_args())?;
        let held = match instance.config {
            None => None,
            Some(_) => Some(self.run(instance, &plan::config_args())?),
        };
        plan::observe(instance, &wanted, &listing, held.as_deref())
    }
}

impl<E: Effects> Resource for PnpmGlobal<E> {
    type Instance = Instance;

    fn get(&self, instance: &Instance) -> Result<Instance, String> {
        Ok(plan::report(instance, &self.observe(instance)?, None))
    }

    fn test(&self, instance: &Instance) -> Result<Instance, String> {
        let observed = self.observe(instance)?;
        Ok(plan::report(instance, &observed, Some(observed.settled())))
    }

    fn set(&self, instance: &Instance) -> Result<Instance, String> {
        let before = self.observe(instance)?;
        if before.settled() {
            return Ok(plan::report(instance, &before, None));
        }
        for args in plan::steps(instance, &before) {
            self.run(instance, &args)?;
        }
        let after = self.observe(instance)?;
        plan::verify(&after)?;
        Ok(plan::report(instance, &after, None))
    }
}
