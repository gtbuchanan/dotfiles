//! The `Dotfiles/Font` resource's shell: it observes what `plan` decides
//! from, asking Windows for its registrations and reading Termux's font file
//! on the platforms that have them, and takes the steps that bring each up to
//! date, reaching outside the process through `Effects`.

use crate::effects::{Effects, Platform};
use crate::error::Error;
use crate::instance::Instance;
use crate::plan::{self, Observed};
use crate::termux_font;
use dotfiles_dsc_resource::{Manifest, Resource};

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
    fn observe(&self, instance: &Instance) -> Result<Observed, Error> {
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
    type Error = Error;

    fn get(&self, instance: &Instance) -> Result<Instance, Error> {
        Ok(plan::report(instance, &self.observe(instance)?, None))
    }

    fn test(&self, instance: &Instance) -> Result<Instance, Error> {
        let observed = self.observe(instance)?;
        Ok(plan::report(instance, &observed, Some(observed.settled())))
    }

    fn set(&self, instance: &Instance) -> Result<Instance, Error> {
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

impl<E: Effects> Manifest for Font<E> {
    const TYPE: &'static str = "Dotfiles/Font";
    const DESCRIPTION: &'static str = "The font files in a directory, made available to the OS: registered with the user on Windows, and on Termux, the one named made the terminal's font. Elsewhere the font system finds the directory itself.";
    const HANDLES_EXIST: bool = false;
    const IMPLEMENTS_PRETEST: bool = true;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instance::fixtures::instance;
    use crate::registry::{Changes, Value};
    use dotfiles_dsc_resource::InDesiredState;
    use std::cell::{Cell, RefCell};
    use std::path::{Path, PathBuf};
    use tempfile::TempDir;

    /// Effects on `platform` whose registry answers `changes` until a
    /// register clears them, with Termux's home in `home`.
    struct Fake {
        platform: Platform,
        changes: RefCell<Changes>,
        registers: Cell<usize>,
        home: TempDir,
        reloads: Cell<usize>,
    }

    impl Fake {
        fn on(platform: Platform) -> Self {
            Self {
                platform,
                changes: RefCell::new(Changes::default()),
                registers: Cell::new(0),
                home: tempfile::tempdir().expect("a temp directory"),
                reloads: Cell::new(0),
            }
        }
    }

    impl Effects for &Fake {
        fn platform(&self) -> Platform {
            self.platform
        }

        fn changes(&self, _dir: &Path) -> Result<Changes, Error> {
            let changes = self.changes.borrow();
            Ok(Changes {
                write: changes.write.clone(),
                remove: changes.remove.clone(),
                unload: changes.unload.clone(),
            })
        }

        fn register(&self, _changes: &Changes) -> Result<(), Error> {
            self.registers.set(self.registers.get() + 1);
            *self.changes.borrow_mut() = Changes::default();
            Ok(())
        }

        fn font_file(&self) -> Result<PathBuf, Error> {
            Ok(self.home.path().join(".termux/font.ttf"))
        }

        fn reload(&self) -> Result<(), Error> {
            self.reloads.set(self.reloads.get() + 1);
            Ok(())
        }
    }

    fn registering() -> Changes {
        Changes {
            write: vec![Value {
                name: "Mono (TrueType)".to_owned(),
                data: r"C:\fonts\Mono.ttf".to_owned(),
            }],
            ..Changes::default()
        }
    }

    #[test]
    fn registers_the_fonts_on_windows() {
        let fake = Fake::on(Platform::Windows);
        *fake.changes.borrow_mut() = registering();
        let actual = Font::new(&fake).set(&instance(Path::new("fonts"), None));
        assert_eq!(actual.ok().map(|state| state.registered), Some(Some(true)));
    }

    #[test]
    fn asks_no_registry_off_windows() {
        let fake = Fake::on(Platform::Other);
        *fake.changes.borrow_mut() = registering();
        let actual = Font::new(&fake).test(&instance(Path::new("fonts"), None));
        assert_eq!(
            actual.ok().map(|state| state.in_desired_state),
            Some(Some(InDesiredState(true)))
        );
    }

    #[test]
    fn refuses_a_termux_font_off_termux() {
        let fake = Fake::on(Platform::Other);
        let actual = Font::new(&fake).get(&instance(Path::new("fonts"), Some("Mono.ttf")));
        assert!(matches!(actual, Err(Error::TermuxFontOffTermux)));
    }

    /// A font directory in `fake`'s home holding `Mono.ttf`.
    #[cfg(unix)]
    fn fonts(fake: &Fake) -> PathBuf {
        let dir = fake.home.path().join("fonts");
        std::fs::create_dir_all(&dir).expect("the font directory");
        std::fs::write(dir.join("Mono.ttf"), "font").expect("the font");
        dir
    }

    #[cfg(unix)]
    #[test]
    fn links_termux_s_font_file_to_the_font() {
        let fake = Fake::on(Platform::Termux);
        let dir = fonts(&fake);
        let _ = Font::new(&fake).set(&instance(&dir, Some("Mono.ttf")));
        let font_file = fake.home.path().join(".termux/font.ttf");
        assert_eq!(
            std::fs::read_link(font_file).ok(),
            Some(dir.join("Mono.ttf"))
        );
    }

    #[cfg(unix)]
    #[test]
    fn reloads_termux_once_the_font_is_linked() {
        let fake = Fake::on(Platform::Termux);
        let dir = fonts(&fake);
        let _ = Font::new(&fake).set(&instance(&dir, Some("Mono.ttf")));
        assert_eq!(fake.reloads.get(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn reloads_nothing_once_termux_has_the_font() {
        let fake = Fake::on(Platform::Termux);
        let dir = fonts(&fake);
        let instance = instance(&dir, Some("Mono.ttf"));
        let _ = Font::new(&fake).set(&instance);
        let _ = Font::new(&fake).set(&instance);
        assert_eq!(fake.reloads.get(), 1);
    }
}
