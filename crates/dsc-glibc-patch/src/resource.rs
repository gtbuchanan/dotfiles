//! The `Dotfiles.Termux/GlibcPatch` resource's shell: it reads the binary's
//! interpreter and finds the loader `plan` compares it with, and runs
//! `grun -c` when the plan says to, reaching outside the process through
//! `Effects`.

use crate::effects::Effects;
use crate::error::Error;
use crate::instance::Instance;
use crate::{interpreter, loader, plan};
use dotfiles_dsc_resource::{Manifest, Resource};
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
    fn loader(&self) -> Result<PathBuf, Error> {
        let prefix = self.effects.prefix()?;
        loader(&prefix, self.effects.arch())
    }

    /// The binary as it stands now: the interpreter it names, and whether
    /// that is `loader`.
    ///
    /// # Errors
    ///
    /// When it can't be read, or is statically linked.
    fn observe(instance: &Instance, loader: &Path) -> Result<(String, bool), Error> {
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
fn current(path: &Path) -> Result<String, Error> {
    let mut file = File::open(path).map_err(|source| Error::Unopenable {
        path: path.to_owned(),
        source,
    })?;
    let named = interpreter(&mut file).map_err(|why| Error::Unreadable {
        path: path.to_owned(),
        why,
    })?;
    plan::dynamic(path, named)
}

impl<E: Effects> Resource for GlibcPatch<E> {
    type Instance = Instance;
    type Error = Error;

    fn get(&self, instance: &Instance) -> Result<Instance, Error> {
        let (interpreter, _) = Self::observe(instance, &self.loader()?)?;
        Ok(instance.actual(interpreter, None))
    }

    fn test(&self, instance: &Instance) -> Result<Instance, Error> {
        let (interpreter, patched) = Self::observe(instance, &self.loader()?)?;
        Ok(instance.actual(interpreter, Some(patched)))
    }

    fn set(&self, instance: &Instance) -> Result<Instance, Error> {
        let loader = self.loader()?;
        if !Self::observe(instance, &loader)?.1 {
            self.effects.grun(&instance.path)?;
        }
        let (interpreter, _) = Self::observe(instance, &loader)?;
        plan::verify(&instance.path, &interpreter, &loader)?;
        Ok(instance.actual(interpreter, None))
    }
}

impl<E: Effects> Manifest for GlibcPatch<E> {
    const TYPE: &'static str = "Dotfiles.Termux/GlibcPatch";
    const DESCRIPTION: &'static str = "One glibc binary, its ELF interpreter pointed at glibc-runner's loader, as grun -c patches it.";
    const HANDLES_EXIST: bool = false;
    const IMPLEMENTS_PRETEST: bool = true;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::naming;
    use dotfiles_dsc_resource::InDesiredState;
    use std::cell::Cell;
    use std::fs;
    use tempfile::TempDir;

    /// Effects on an aarch64 machine under the prefix `/usr`, whose `grun
    /// -c` rewrites the binary to name `patches_to`, and counts its runs.
    struct Fake {
        patches_to: String,
        grun_runs: Cell<usize>,
        arch: &'static str,
    }

    const LOADER: &str = "/usr/glibc/lib/ld-linux-aarch64.so.1";

    impl Fake {
        fn patching_to(interpreter: &str) -> Self {
            Self {
                patches_to: interpreter.to_owned(),
                grun_runs: Cell::new(0),
                arch: "aarch64",
            }
        }
    }

    impl Effects for &Fake {
        fn prefix(&self) -> Result<PathBuf, Error> {
            Ok(PathBuf::from("/usr"))
        }

        fn arch(&self) -> &str {
            self.arch
        }

        fn grun(&self, path: &Path) -> Result<(), Error> {
            self.grun_runs.set(self.grun_runs.get() + 1);
            fs::write(path, naming(&self.patches_to))
                .map_err(|source| Error::GrunUnrunnable { source })
        }
    }

    /// An instance naming a binary in `dir` that names `interpreter`.
    fn binary(dir: &TempDir, interpreter: &str) -> Instance {
        let path = dir.path().join("tool");
        fs::write(&path, naming(interpreter)).expect("the binary");
        Instance {
            path,
            interpreter: None,
            in_desired_state: None,
        }
    }

    #[test]
    fn sets_nothing_on_a_binary_naming_the_loader() {
        let dir = tempfile::tempdir().expect("a temp directory");
        let fake = Fake::patching_to(LOADER);
        let _ = GlibcPatch::new(&fake).set(&binary(&dir, LOADER));
        assert_eq!(fake.grun_runs.get(), 0);
    }

    #[test]
    fn reports_the_loader_once_grun_patched_the_binary() {
        let dir = tempfile::tempdir().expect("a temp directory");
        let fake = Fake::patching_to(LOADER);
        let actual = GlibcPatch::new(&fake).set(&binary(&dir, "/lib/ld-linux-aarch64.so.1"));
        assert_eq!(
            actual.expect("a state").interpreter.as_deref(),
            Some(LOADER)
        );
    }

    #[test]
    fn fails_when_grun_leaves_another_interpreter() {
        let dir = tempfile::tempdir().expect("a temp directory");
        let fake = Fake::patching_to("/lib/ld.so");
        let actual = GlibcPatch::new(&fake).set(&binary(&dir, "/lib/ld.so"));
        assert!(matches!(actual, Err(Error::Unpatched { .. })));
    }

    #[test]
    fn tests_a_binary_naming_another_interpreter_as_out_of_state() {
        let dir = tempfile::tempdir().expect("a temp directory");
        let fake = Fake::patching_to(LOADER);
        let actual = GlibcPatch::new(&fake).test(&binary(&dir, "/lib/ld.so"));
        assert_eq!(
            actual.expect("a state").in_desired_state,
            Some(InDesiredState(false))
        );
    }

    #[test]
    fn refuses_a_machine_glibc_runner_has_no_loader_for() {
        let dir = tempfile::tempdir().expect("a temp directory");
        let fake = Fake {
            arch: "x86_64",
            ..Fake::patching_to(LOADER)
        };
        assert!(matches!(
            GlibcPatch::new(&fake).get(&binary(&dir, LOADER)),
            Err(Error::NoLoader { arch }) if arch == "x86_64"
        ));
    }
}
