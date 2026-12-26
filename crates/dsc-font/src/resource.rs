//! The `Dotfiles/Font` resource's shell: it observes what `plan` decides
//! from, asking Windows for its registrations and reading Termux's font file
//! on the platforms that have them, and takes the steps that bring each up to
//! date, reaching outside the process through `Effects`.

use crate::effects::{Effects, Platform};
use crate::instance::Instance;
use crate::plan::{self, Observed};
use crate::termux_font;
use dotfiles_dsc_resource::Resource;

/// The resource: the fonts in a directory made available to the OS, as
/// `Instance` describes, reaching outside the process through `effects`.
pub struct Font<E> {
    effects: E,
}

impl<E: Effects> Font<E> {
    /// The resource, acting through `effects`.
    pub fn new(effects: E) -> Self {
        Self { effects }
    }

    /// What `instance` has of its desired state now.
    ///
    /// # Errors
    ///
    /// When the instance can't be applied here, or what it observes can't be
    /// read.
    fn observe(&self, instance: &Instance) -> Result<Observed, String> {
        let platform = self.effects.platform();
        plan::validate(instance, platform)?;
        let registry = match platform {
            Platform::Windows => Some(self.effects.changes(&instance.path)?),
            Platform::Termux | Platform::Other => None,
        };
        let termux = instance
            .termux_font
            .as_deref()
            .map(|font| {
                termux_font::observe(
                    &self.effects.font_file()?,
                    &instance.path,
                    font,
                    instance.revision.as_deref(),
                )
            })
            .transpose()?;
        Ok(Observed { registry, termux })
    }
}

impl<E: Effects> Resource for Font<E> {
    type Instance = Instance;

    fn get(&self, instance: &Instance) -> Result<Instance, String> {
        Ok(plan::report(instance, &self.observe(instance)?, None))
    }

    fn test(&self, instance: &Instance) -> Result<Instance, String> {
        let observed = self.observe(instance)?;
        Ok(plan::report(instance, &observed, Some(observed.settled())))
    }

    fn set(&self, instance: &Instance) -> Result<Instance, String> {
        let observed = self.observe(instance)?;
        if let Some(changes) = &observed.registry {
            self.effects.register(changes)?;
        }
        if let (Some(font), Some(state)) = (instance.termux_font.as_deref(), observed.termux) {
            termux_font::set(
                &self.effects.font_file()?,
                &instance.path,
                font,
                instance.revision.as_deref(),
                state,
                || self.effects.reload(),
            )?;
        }
        Ok(plan::report(instance, &self.observe(instance)?, None))
    }
}
