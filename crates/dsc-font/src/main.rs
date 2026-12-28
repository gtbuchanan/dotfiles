//! `dsc-font`: the `Dotfiles/Font` DSC resource, which makes the font files in
//! a directory available to the OS. On Windows it registers each with the
//! user; on Termux, given a `termuxFont`, it makes that font the terminal's.
//! Elsewhere the font system finds the directory itself, and the resource has
//! nothing to do. dsc runs it per instance as `get`, `test` or `set`, passing
//! the instance as JSON; see dsc-font.dsc.resource.json beside this crate's
//! manifest.

#[cfg(windows)]
mod windows;

use dotfiles_dsc_font::effects::{Effects, Platform};
use dotfiles_dsc_font::error::Error;
use dotfiles_dsc_font::registry::Changes;
use dotfiles_dsc_font::resource::Font;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

/// The resource's effects as the binary has them: the OS it was built for,
/// the registry on Windows, and Termux's home and reload command.
struct Live;

impl Effects for Live {
    fn platform(&self) -> Platform {
        if cfg!(windows) {
            Platform::Windows
        } else if cfg!(target_os = "android") {
            Platform::Termux
        } else {
            Platform::Other
        }
    }

    #[cfg(windows)]
    fn changes(&self, dir: &Path) -> Result<Changes, Error> {
        windows::changes(dir)
    }

    #[cfg(not(windows))]
    fn changes(&self, _dir: &Path) -> Result<Changes, Error> {
        Err(Error::RegistrationOffWindows)
    }

    #[cfg(windows)]
    fn register(&self, changes: &Changes) -> Result<(), Error> {
        windows::register(changes)
    }

    #[cfg(not(windows))]
    fn register(&self, _changes: &Changes) -> Result<(), Error> {
        Err(Error::RegistrationOffWindows)
    }

    fn font_file(&self) -> Result<PathBuf, Error> {
        std::env::var_os("HOME")
            .map(|home| PathBuf::from(home).join(".termux/font.ttf"))
            .ok_or(Error::NoHome)
    }

    fn reload(&self) -> Result<(), Error> {
        let status = Command::new("termux-reload-settings")
            .status()
            .map_err(|source| Error::ReloadUnrunnable { source })?;
        if status.success() {
            Ok(())
        } else {
            Err(Error::ReloadFailed { status })
        }
    }
}

/// `error` worded for dsc, which quotes it to whoever ran the configuration.
fn render_error(error: &Error) -> String {
    match error {
        Error::TermuxFontOffTermux => "termuxFont applies on Termux only".to_owned(),
        Error::NotAFileName { font } => format!("termuxFont {font:?} isn't a file name"),
        Error::NameClash { dir, name } => {
            format!("two fonts in {dir} would both register as {name}")
        }
        Error::DirectoryUnreadable { path, source } => {
            format!("couldn't read {}: {source}", path.display())
        }
        Error::EntryUninspectable { path, source } => {
            format!("couldn't inspect {}: {source}", path.display())
        }
        Error::NotUnicode { path } => format!("{} isn't valid Unicode", path.display()),
        Error::NoFont { dir, font } => format!("{} has no font {font}", dir.display()),
        Error::FontFileLink(error) => dotfiles_dsc_symlink::render::render_error(error),
        Error::ReloadUnrecordable { source } => format!("couldn't record the reload: {source}"),
        Error::NoHome => "HOME is not set".to_owned(),
        Error::RegistrationOffWindows => "only Windows registers fonts".to_owned(),
        Error::KeyUnopenable { key, source } => format!("couldn't open {key}: {source}"),
        Error::ValueUnwritable { name, source } => format!("couldn't register {name}: {source}"),
        Error::ValueUndeletable { name, source } => {
            format!("couldn't unregister {name}: {source}")
        }
        Error::ReloadUnrunnable { source } => {
            format!("couldn't run termux-reload-settings: {source}")
        }
        Error::ReloadFailed { status } => format!("termux-reload-settings failed: {status}"),
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run("dsc-font", &Font::new(Live), render_error)
}

#[cfg(test)]
mod tests {
    use super::render_error;
    use dotfiles_dsc_font::error::Error;
    use std::io;
    use std::path::PathBuf;

    fn denied() -> io::Error {
        io::Error::other("access denied")
    }

    #[test]
    fn words_two_fonts_under_one_name() {
        let error = Error::NameClash {
            dir: r"C:\fonts".to_owned(),
            name: "Mono (TrueType)".to_owned(),
        };
        assert_eq!(
            render_error(&error),
            r"two fonts in C:\fonts would both register as Mono (TrueType)"
        );
    }

    #[test]
    fn words_an_unreadable_directory() {
        let error = Error::DirectoryUnreadable {
            path: PathBuf::from("fonts"),
            source: denied(),
        };
        assert_eq!(render_error(&error), "couldn't read fonts: access denied");
    }

    #[test]
    fn words_an_uninspectable_entry() {
        let error = Error::EntryUninspectable {
            path: PathBuf::from("Mono.ttf"),
            source: denied(),
        };
        assert_eq!(
            render_error(&error),
            "couldn't inspect Mono.ttf: access denied"
        );
    }

    #[test]
    fn words_a_path_that_isn_t_unicode() {
        let error = Error::NotUnicode {
            path: PathBuf::from("fonts"),
        };
        assert_eq!(render_error(&error), "fonts isn't valid Unicode");
    }

    #[test]
    fn words_a_link_failure_as_the_symlink_resource_does() {
        let error = Error::FontFileLink(dotfiles_dsc_symlink::error::Error::DirectoryInTheWay {
            path: PathBuf::from("font.ttf"),
        });
        assert_eq!(render_error(&error), "won't replace the directory font.ttf");
    }

    #[test]
    fn words_an_unrecorded_reload() {
        let error = Error::ReloadUnrecordable { source: denied() };
        assert_eq!(
            render_error(&error),
            "couldn't record the reload: access denied"
        );
    }

    #[test]
    fn words_a_missing_home() {
        assert_eq!(render_error(&Error::NoHome), "HOME is not set");
    }

    #[test]
    fn words_registering_off_windows() {
        assert_eq!(
            render_error(&Error::RegistrationOffWindows),
            "only Windows registers fonts"
        );
    }

    #[test]
    fn words_an_unopenable_key() {
        let error = Error::KeyUnopenable {
            key: r"Software\Fonts",
            source: denied(),
        };
        assert_eq!(
            render_error(&error),
            r"couldn't open Software\Fonts: access denied"
        );
    }

    #[test]
    fn words_a_failed_registration() {
        let error = Error::ValueUnwritable {
            name: "Mono (TrueType)".to_owned(),
            source: denied(),
        };
        assert_eq!(
            render_error(&error),
            "couldn't register Mono (TrueType): access denied"
        );
    }

    #[test]
    fn words_a_failed_unregistration() {
        let error = Error::ValueUndeletable {
            name: "Mono (TrueType)".to_owned(),
            source: denied(),
        };
        assert_eq!(
            render_error(&error),
            "couldn't unregister Mono (TrueType): access denied"
        );
    }

    #[test]
    fn words_a_reload_that_could_not_run() {
        let error = Error::ReloadUnrunnable { source: denied() };
        assert_eq!(
            render_error(&error),
            "couldn't run termux-reload-settings: access denied"
        );
    }
}
