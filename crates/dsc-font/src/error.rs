//! Why a `Dotfiles/Font` operation failed, as data, with each message wording
//! only its own part and leaving its cause to its source.

use std::io;
use std::path::PathBuf;
use std::process::ExitStatus;

/// Why an operation failed.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The instance names a `termuxFont` off Termux.
    #[error("termuxFont applies on Termux only")]
    TermuxFontOffTermux,
    /// The instance's `termuxFont` is anything but a file name.
    #[error("termuxFont {font:?} isn't a file name")]
    NotAFileName { font: String },
    /// Two fonts in `dir` would register under `name`.
    #[error("two fonts in {dir} would both register as {name}")]
    NameClash { dir: String, name: String },
    /// The font directory `path` couldn't be read.
    #[error("couldn't read {}", path.display())]
    DirectoryUnreadable { path: PathBuf, source: io::Error },
    /// The entry `path` in the font directory couldn't be inspected.
    #[error("couldn't inspect {}", path.display())]
    EntryUninspectable { path: PathBuf, source: io::Error },
    /// `path` isn't valid Unicode, which a registration needs.
    #[error("{} isn't valid Unicode", path.display())]
    NotUnicode { path: PathBuf },
    /// The font directory `dir` holds no `font`.
    #[error("{} has no font {font}", dir.display())]
    NoFont { dir: PathBuf, font: String },
    /// Termux's font file couldn't be read or linked.
    #[error(transparent)]
    FontFileLink(dotfiles_dsc_symlink::error::Error),
    /// The record of Termux's reload couldn't be written.
    #[error("couldn't record the reload")]
    ReloadUnrecordable { source: io::Error },
    /// `HOME` isn't set, so Termux's font file has no path.
    #[error("HOME is not set")]
    NoHome,
    /// Fonts are registered off Windows.
    #[error("only Windows registers fonts")]
    RegistrationOffWindows,
    /// The registry key `key` couldn't be opened.
    #[error("couldn't open {key}")]
    KeyUnopenable {
        key: &'static str,
        source: io::Error,
    },
    /// The registry value registering the font `name` couldn't be written.
    #[error("couldn't register {name}")]
    ValueUnwritable { name: String, source: io::Error },
    /// The registry value registering the font `name` couldn't be deleted.
    #[error("couldn't unregister {name}")]
    ValueUndeletable { name: String, source: io::Error },
    /// `termux-reload-settings` couldn't be run.
    #[error("couldn't run termux-reload-settings")]
    ReloadUnrunnable { source: io::Error },
    /// `termux-reload-settings` ran and failed.
    #[error("termux-reload-settings failed: {status}")]
    ReloadFailed { status: ExitStatus },
}

#[cfg(test)]
mod tests {
    use super::Error;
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
            error.to_string(),
            r"two fonts in C:\fonts would both register as Mono (TrueType)"
        );
    }

    #[test]
    fn words_an_unreadable_directory() {
        let error = Error::DirectoryUnreadable {
            path: PathBuf::from("fonts"),
            source: denied(),
        };
        assert_eq!(error.to_string(), "couldn't read fonts");
    }

    #[test]
    fn words_an_uninspectable_entry() {
        let error = Error::EntryUninspectable {
            path: PathBuf::from("Mono.ttf"),
            source: denied(),
        };
        assert_eq!(error.to_string(), "couldn't inspect Mono.ttf");
    }

    #[test]
    fn words_a_path_that_isn_t_unicode() {
        let error = Error::NotUnicode {
            path: PathBuf::from("fonts"),
        };
        assert_eq!(error.to_string(), "fonts isn't valid Unicode");
    }

    #[test]
    fn words_a_link_failure_as_the_symlink_resource_does() {
        let error = Error::FontFileLink(dotfiles_dsc_symlink::error::Error::DirectoryInTheWay {
            path: PathBuf::from("font.ttf"),
        });
        assert_eq!(error.to_string(), "won't replace the directory font.ttf");
    }

    #[test]
    fn words_an_unrecorded_reload() {
        let error = Error::ReloadUnrecordable { source: denied() };
        assert_eq!(error.to_string(), "couldn't record the reload");
    }

    #[test]
    fn words_a_missing_home() {
        assert_eq!(Error::NoHome.to_string(), "HOME is not set");
    }

    #[test]
    fn words_registering_off_windows() {
        assert_eq!(
            Error::RegistrationOffWindows.to_string(),
            "only Windows registers fonts"
        );
    }

    #[test]
    fn words_an_unopenable_key() {
        let error = Error::KeyUnopenable {
            key: r"Software\Fonts",
            source: denied(),
        };
        assert_eq!(error.to_string(), r"couldn't open Software\Fonts");
    }

    #[test]
    fn words_a_failed_registration() {
        let error = Error::ValueUnwritable {
            name: "Mono (TrueType)".to_owned(),
            source: denied(),
        };
        assert_eq!(error.to_string(), "couldn't register Mono (TrueType)");
    }

    #[test]
    fn words_a_failed_unregistration() {
        let error = Error::ValueUndeletable {
            name: "Mono (TrueType)".to_owned(),
            source: denied(),
        };
        assert_eq!(error.to_string(), "couldn't unregister Mono (TrueType)");
    }

    #[test]
    fn words_a_reload_that_could_not_run() {
        let error = Error::ReloadUnrunnable { source: denied() };
        assert_eq!(error.to_string(), "couldn't run termux-reload-settings");
    }

    #[test]
    fn words_a_termux_font_that_is_not_a_file_name() {
        let error = Error::NotAFileName {
            font: "../Mono.ttf".to_owned(),
        };
        assert_eq!(
            error.to_string(),
            "termuxFont \"../Mono.ttf\" isn't a file name"
        );
    }

    #[test]
    fn words_a_directory_without_the_font() {
        let error = Error::NoFont {
            dir: PathBuf::from("fonts"),
            font: "Mono.ttf".to_owned(),
        };
        assert_eq!(error.to_string(), "fonts has no font Mono.ttf");
    }
}
