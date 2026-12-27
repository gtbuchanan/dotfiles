//! The `Dotfiles/WinGetPackage` resource's shell: it asks winget which
//! packages are installed, and imports or uninstalls the rest, all through
//! `Effects`.

use crate::effects::Effects;
use crate::instance::Instance;
use crate::{
    Unsettled, WINGET, exported, import_document, installed, listed, plan, source_details,
    uninstalls, unsettled,
};
use dotfiles_dsc_resource::Resource;

/// The resource: a list of winget packages kept installed or absent, as
/// `Instance` describes, reaching winget through `effects`.
pub struct WinGetPackage<E> {
    effects: E,
}

impl<E: Effects> WinGetPackage<E> {
    /// The resource, acting through `effects`.
    pub fn new(effects: E) -> Self {
        Self { effects }
    }

    /// The packages of `instance` winget doesn't hold as asked. Only the
    /// winget source has an export to read; another source asks per
    /// package, as a failed or unreadable export does.
    ///
    /// # Errors
    ///
    /// When a package's `winget list` fails.
    fn observe(&self, instance: &Instance) -> Result<Unsettled, String> {
        let exported = (instance.source == WINGET)
            .then(|| self.effects.export())
            .flatten()
            .and_then(|json| exported(&json).ok());
        unsettled(&instance.packages, instance.exist, |id| {
            installed(id, exported.as_ref(), |id| {
                let (code, printed) = self.effects.list(id, &instance.source)?;
                listed(code, &printed)
            })
        })
    }
}

impl<E: Effects> Resource for WinGetPackage<E> {
    type Instance = Instance;

    fn get(&self, instance: &Instance) -> Result<Instance, String> {
        Ok(instance.report(&self.observe(instance)?, None))
    }

    fn test(&self, instance: &Instance) -> Result<Instance, String> {
        let unsettled = self.observe(instance)?;
        Ok(instance.report(&unsettled, Some(unsettled.is_settled())))
    }

    /* dsc skips `test` for a resource that implements its own pretest, so
     * this runs on every apply: a list already held starts no install. */
    fn set(&self, instance: &Instance) -> Result<Instance, String> {
        let before = self.observe(instance)?;
        if before.is_settled() {
            return Ok(instance.report(&before, None));
        }
        /* The import file's schema requires the source in full, as `winget
         * source export` reports it. */
        if let Unsettled::Missing(missing) = &before {
            let details = source_details(&self.effects.sources()?, &instance.source)?;
            self.effects.import(&import_document(&details, missing))?;
        }
        for args in uninstalls(&before, &instance.source) {
            self.effects.run(&args)?;
        }
        let after = self.observe(instance)?;
        plan::verify(&after)?;
        Ok(instance.report(&after, None))
    }
}
