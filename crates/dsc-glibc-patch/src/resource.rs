//! The `Dotfiles.Termux/GlibcPatch` resource's shell: it reads the binary's
//! interpreter and finds the loader `plan` compares it with, and runs
//! `grun -c` when the plan says to, reaching outside the process through
//! `Effects`.

use crate::effects::Effects;
use crate::instance::Instance;
use crate::{interpreter, loader, plan};
use dotfiles_dsc_resource::Resource;
use std::fs::File;
use std::path::{Path, PathBuf};

/// The resource: one binary patched for glibc-runner, as `Instance`
/// describes, reaching outside the process through `effects`.
pub struct GlibcPatch<E> {
    effects: E,
}

impl<E: Effects> GlibcPatch<E> {
    /// The resource, acting through `effects`.
    pub fn new(effects: E) -> Self {
        Self { effects }
    }

    /// The loader glibc-runner installs for this machine.
    ///
    /// # Errors
    ///
    /// When the prefix is unknown, or glibc-runner ships no loader for the
    /// machine.
    fn loader(&self) -> Result<PathBuf, String> {
        loader(&self.effects.prefix()?, self.effects.arch())
    }

    /// The binary as it stands now: the interpreter it names, and whether
    /// that is `loader`.
    ///
    /// # Errors
    ///
    /// When it can't be read, or is statically linked.
    fn observe(instance: &Instance, loader: &Path) -> Result<(String, bool), String> {
        let interpreter = current(&instance.path)?;
        let patched = plan::patched(&interpreter, loader);
        Ok((interpreter, patched))
    }
}

/// The interpreter the binary at `path` names.
///
/// # Errors
///
/// When it can't be read, or is statically linked.
fn current(path: &Path) -> Result<String, String> {
    let mut file =
        File::open(path).map_err(|error| format!("couldn't open {}: {error}", path.display()))?;
    let named = interpreter(&mut file).map_err(|error| format!("{}: {error}", path.display()))?;
    plan::dynamic(path, named)
}

impl<E: Effects> Resource for GlibcPatch<E> {
    type Instance = Instance;

    fn get(&self, instance: &Instance) -> Result<Instance, String> {
        let (interpreter, _) = Self::observe(instance, &self.loader()?)?;
        Ok(instance.actual(interpreter, None))
    }

    fn test(&self, instance: &Instance) -> Result<Instance, String> {
        let (interpreter, patched) = Self::observe(instance, &self.loader()?)?;
        Ok(instance.actual(interpreter, Some(patched)))
    }

    fn set(&self, instance: &Instance) -> Result<Instance, String> {
        let loader = self.loader()?;
        if !Self::observe(instance, &loader)?.1 {
            self.effects.grun(&instance.path)?;
        }
        let (interpreter, _) = Self::observe(instance, &loader)?;
        plan::verify(&instance.path, &interpreter, &loader)?;
        Ok(instance.actual(interpreter, None))
    }
}
